---
plan_id: PLAN-1375
status: drafting
feature_name: M3 W5 A09a · 语料差集、历史债务与 Gen1 对账
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-17
plan_revision: 2
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-ac, auto-a2r]
current_step: 0
total_steps: 7
---

# [PLAN-1375] M3 W5 A09a · 语料差集、历史债务与 Gen1 对账

## 0. 变更摘要

先交 W3 作者与债务基线，再把 A08 和 Linux 制备入口的采用提交纳入同版清单。重算 A02 的 Gen1 单代差异，给 Windows 与 Aunix 发同一份可重建的检查集合。

## 1. 目标

每一个原有检查都能定位当前去向，新增承诺都有独立预期。已交、失败、跳过、未声明、未执行和须裁定的差异可以逐键还原。没有把 Gen1 混进直接 AC。

## 2. 架构方案

`crates/auto-lang/src/bin/auto-case.rs` 的 identity-inventory 给身份，migration-inventory v2 还原多文件和预期。沿 `crates/auto-test-cases/src/ac_gen1.rs::freeze_corpus_manifest` 再投影到 Gen1。两种统计单位分别核算，Case 不能直接当 check 数。

## 3. 技术栈

PowerShell 7、Rust、AutoDown、JSON/JSONL、AAC Gen1 工具。 采用本仓锁定的工具链与 [固定测试组](../../scripts/test-groups.toml)。复用已注册测试和真实产物，新增夹具在 §5 标为拟增。

## 4. 需求分析与背景调查

依据 [Design 78 §11](../design/78-v06-aace-and-product-architecture.md#m3-wave5)、[A09a 主排期](../design/strategy/v06-m3-wave45.md#a09a)、[规范总览](../specs/overview.md)及[作者规范](../specs/auto-test-case/feature-organized-corpus.md)、[1352](archive/1352-m3-language-feature-matrix.md)、[1353 §6～7](archive/1353-m3-aac-corpus-reconciliation.md)。规划基面 `bd3845a36f`，实测另记采用提交。

A01 是 46 文件、737 Case、2784 检查。A02 同期 648 必验，510 PASS、18 FAIL、120 named_gap、89 excluded、0 adapter_error。W3 合入后从 47 文件静态读到 816 个唯一 Case、3088 处检查，其中 346 个 #ignore。启用 AV 748、直接 AC 633、A2R 665。该快照供找差异，正式结果取工具发现。

**前置与分工**　T-01～03 可立即独立清点。T-04、05 最终轮接 1370～1374 的采用内容和 1377 早交的制备工具，按[同版顺序](../design/strategy/v06-m3-wave45.md#freeze)与 1376/1377 约定候选。主写清单和差异汇总，不改语言实现或刷新金样。 按[共享文件顺序](../design/strategy/v06-m3-wave45.md#writers)办理。用户已授权本轮设计与立项，分派实施后仅在 auto-lang 本案范围工作。其他仓只读核对，需改动时交责任仓。

## 5. 详细设计

### 5.1 三个时间点的身份

1. 取 A01 的 `3bf500cf35`、W3 的 `bd3845a36f` 和本轮候选。先用 `git rev-parse --verify` 和 `git ls-tree` 确认来源。历史作者与当前工具分开标注，确认导出的套件与作者均相对于该轮独立根目录解析。用 `git archive <提交> crates/auto-lang/test/cases` 将旧输入分别导出到材料目录，保留相对结构与字节，核外部引用。禁止回退主检出。历史格式不能被现工具读取时，依据归档原清单核差异并标记哪些只能恢复作者事实。
2. 每轮输出完整提交、锁文件、suite 及各作者、依赖文件和工具哈希。按相对套件名、`case`、`check` 建唯一键。例内重复标题以解析后的 ID 区分。另比源/预期摘要、虚拟路径、兄弟文件、recipe、能力、状态和跳过理由。套件索引哈希不变也要核所引文件。
3. 对旧→新做全外连接。旧独有先查删除或改名依据，新独有查计划归属。改名给一对一证据。相同键查身份和预期变化。对每端再从已承诺功能反查没有声明的行。以 1367 的 23×3=69 格做控制，47 启用、13 直接 AC 跳过、9 A2R 未声明。11_modules 以外的 legacy-global 单列。
4. 分开保留历史 VM 检查、67 个 Python 范围项和 54 条旧库迁移去向。核 `crates/auto-lang/test/cases/language/migration/legacy-map.tsv` 实际位置和旧 ID。对照 1366 已关闭的 D-1347-01/02、1369 文件网络实证及 A08 各自的验收，清理矩阵中的过期分派。原债按每行证据更新。

### 5.2 两笔独立候选的决策材料

- D-1346-01 先查 `[]T` 和 `List<T>` 的真实解析入口、预算单位及历史 1024 层成功记录。搜是否已有上限或共同辅助函数。比较合法浅层、混合写法、错误定界符与诊断位置。需要深度压力时隔离有界子进程，出现异常即停止该探针，不在测试宿主重演栈溢出。输出适用入口、兼容范围、上限判定人和待立项条件，不自行设阈值。
- D-1361-01 用独立的 931 组复验五行。逐一比较 main.rs、generated.rs、a2x_runtime.rs 和 manifest.json 的摘要，区分发射语义、共享附加运行时与快照元数据。必要时用 `ace-a2x` 的 `a2r_owned_temporaries_931` 交叉核真实行为。仍失败就交 A2R 负责人单独立项，不把一组通过折算为另一组通过。

### 5.3 交付 A02 增量

按 1353 §6 V-01～04 原方法。清单按 Case 算，必验 = PASS + FAIL + named_gap，排除另列，适配器错误必须清零。每个变更或非通过项附原因、能力归属、可复验入口和 M4～M7 接收方。原 1143 的六类 116 项按原身份逐类核，未配对项保留。Gen1 全矩阵出现合法 FAIL 时计入差距。不能宣称三代认证。

### 5.4 同一作者、分平台对账（r2）

按 [Design 83](../design/83-spark-native-linux-and-arm64.md#identity) 和 [M3.5 分工](../design/strategy/v06-m35-delivery-roadmap.md#writers) 办理。保留原 suite/case/check 主键，另建构建与执行记录。运行键至少含版本、宿主、输出三元组与 ABI、执行机架构、后端及运行配置。窗口协议只用于图形消费者。Windows 原生、Windows → Aunix、Spark 原生、Spark → Aunix 四类来源分别记。用 1078.baseline-value 和 1085.multifile-call 演示同一键在多台机器的投影。跨构建源重放不增加同一目标的语义分母。已有 69 格仅描述三后端承诺，切勿乘平台数推定实跑。ARM 未接入时给 1383、1384、S3e 留未验列与重建输入。

**合入交接**　把候选提交、重建命令、哈希、各端合计、变化键与例外表写入 §9 和矩阵。交 1376、1377、1378 同一提交。后继须能在本案材料清理后重建。 同步[总表](../design/strategy/v06-m3-delivery-roadmap.md#wave-5)与[本案排期](../design/strategy/v06-m3-wave45.md#a09a)的状态、提交和归档链接。

### 规范增量

下表为拟沉淀项。独立复审核实后按实填前置元数据。若仅补证据而无合同变化，记录对应原因，不扩展后端承诺。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/language-feature-matrix.md` | 从 A01 和零散交接重整到 W5 候选逐域差集 | 对齐三端选择 | AC-01、AC-02 |
| SD-02 | modify | `docs/specs/auto-ac/aac-certification.md` | 在原 A02 后单列同版 Gen1 差异与未配对项 | 保留认证边界 | AC-03 |

## 6. 测试设计

**全部待执行。** V-01～06 由 work 执行，review 独立复核，merge 核冻结输入与适用并集。§5 的完整路径及精确值是相应检查的一部分。

| ID | 输入与实际入口 | 应观察的结果和反控 | 验收 |
|---|---|---|---|
| V-01 | A01、W3、候选三次发现 | 键唯一且非空，两两增删改可重算，重复 VM 标题不丢行 | AC-01 |
| V-02 | 副本删一键、重复一键、替换一条 PASS 的预期摘要和改 RUN 为 SKIP | 每种变异都能指出具体键，原件仍满足对账，69 格控制保持 | AC-01 |
| V-03 | 931 原组、类型深度分派及 A08 债务原例 | 区分真实故障与旧记录，未修有负责人、影响、决策点和重验条件 | AC-02 |
| V-04 | Gen1 冻结、准备、单代重放和回执测试 | 选择完整，实际有 PASS，reused=0，原始失败保留，伪全绿和漏行拒绝 | AC-03 |
| V-05 | 由另一干净树按交付命令重建 | 输入和结果键可还原。工具变化或不同源摘要须显式报差，不能跨版本借证 | AC-02 |
| V-06 | 对两个样本调换输出架构、删除执行机字段及重复同一目标的另一份制备记录 | 源计数稳定，身份缺失或不符能定位，制备记录分列，缺实测仍未验 | AC-06 |

### 操作顺序

在本案专树按[执行指南](../guides/m3-wave45-execution.md)第 1 节设置 `$plan = 1375` 和独立新轮次 `$P`。以下为清点和冻结。默认 target 位于专树。若本树使用已登记的外置 target，按实际产物路径调整。

```powershell
$env:AUTO_LANG_ROOT = (Get-Location).Path
$env:AUTO_PLAN_ARTIFACTS = $P
$env:TEMP = (New-Item -ItemType Directory -Path "$P/tmp").FullName
$env:TMP = $env:TEMP
$suite = (Resolve-Path crates/auto-lang/test/cases/language.suite.ad).Path
cargo build -p auto-lang --bin auto-case
if ($LASTEXITCODE) { throw 'auto-case build failed' }
$exe = (Resolve-Path target/debug/auto-case.exe).Path
& $exe identity-inventory --suite $suite > "$P/identity.json"
if ($LASTEXITCODE) { throw 'identity inventory failed' }
& $exe migration-inventory --schema-version 2 --suite $suite > "$P/migration.json"
if ($LASTEXITCODE) { throw 'migration inventory failed' }
$env:AAC1054_CL_SUITE = $suite
$run = $P
$env:AAC1054_CL_OUT = (New-Item -ItemType Directory -Path "$P/current").FullName
cargo test -p auto-test-cases --lib ac_gen1::tests::gen1_cl_corpus_freeze -- --ignored --exact --nocapture
if ($LASTEXITCODE) { throw 'freeze failed' }
```

确认冻结测试实际执行 1 条且 `current/cl-corpus-manifest.json` 存在。先把发现结果交两平台。按 [1353 §6 V-02](archive/1353-m3-aac-corpus-reconciliation.md) 在同一专树会话准备独立 Gen1 工具。`$run/gen1` 必须尚不存在。

```powershell
foreach ($key in 'ACE_PREPARE_GEN1_COMPILE_ONLY','ACE_AAC1053_BRIDGE','ACE_AAC1053_WORKER','AC_GEN1_WORKER') {
    [Environment]::SetEnvironmentVariable($key,$null,'Process')
}
cargo build --profile runtime-release --target x86_64-pc-windows-msvc -p ace-collections-runtime -p ace-text-runtime
if ($LASTEXITCODE) { throw 'runtime build failed' }
$rt = (Resolve-Path target/x86_64-pc-windows-msvc/runtime-release).Path
$env:ACE_AAC_COLLECTIONS_LIB = Join-Path $rt 'ace_collections_runtime.lib'
$env:ACE_AAC_TEXT_LIB = Join-Path $rt 'ac_text_runtime.lib'
$env:ACE_AV_C_PROVIDER_DIR = (Resolve-Path crates/foreign-contract/c/parity1093_c).Path
cargo run -p ace-abi --bin prepare-av-providers
if ($LASTEXITCODE) { throw 'provider build failed' }
$env:ACE_AV_PROVIDER_ROOT = (Resolve-Path target/debug).Path
cargo build -p ace-aac-bridge --bin ace-aac-bridge
if ($LASTEXITCODE) { throw 'bridge failed' }
cargo build -p ace-aac-gen1-conformance --bin gen1-worker
if ($LASTEXITCODE) { throw 'worker failed' }
$env:AAC1053_GEN1_DIR = Join-Path $run 'gen1'
cargo run -p ace-aac-gen1-conformance --bin prepare-gen1 -- $env:AAC1053_GEN1_DIR
if ($LASTEXITCODE) { throw 'prepare-gen1 failed' }
```

核 `aac1053-gen1.exe`、`aac1053-compile.exe`、worker、bridge、driver/compile/tools/scalar-trap 四份 manifest 和实际 provider，拒绝 SKIPPED 假成功。保留 CL_SUITE、CL_OUT，先移除旧的续跑设置。

```powershell
foreach ($key in 'RESUME','START_CASE','STOP_ON_FAIL','CHECKPOINT_FILE','BOOT_DIR') {
    [Environment]::SetEnvironmentVariable("AAC1054_CL_$key",$null,'Process')
}
$env:AAC1054_CL_GENERATION = 'gen1'
cargo test -p auto-test-cases --lib ac_gen1::tests::gen1_cl_matrix_replay -- --ignored --exact --nocapture --test-threads=1
if ($LASTEXITCODE) { throw 'inspect receipt and real rows' }
cargo test -p auto-test-cases --lib ac_gen1_receipt::tests::
if ($LASTEXITCODE) { throw 'receipt controls failed' }
cargo test -p auto-test-cases --lib ac_gen1::tests::pinned_worker_
if ($LASTEXITCODE) { throw 'worker controls failed' }
```

逐行核 `gen1-cl-rows.jsonl`、`gen1-cl-receipt.json` 与冻结表。按[指南 §3](../guides/m3-wave45-execution.md#gates)分别准备执行 `case-a2r-owned-temporaries-931`，及已设置 `AAC1053_GEN1_DIR` 后的 `case-aac-gen1-language-parity`。显式 Gen1 检查数与单代矩阵分列。完整回放与其他 Agent 负载错开，Windows 排除 Linux/WSL。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、02 历史与当前身份可逆，反控真实失败。 |
| AC-02 | work | V-03、05 各例外有处置及影响，接收方可重建，合同内失败有明确阻断。 |
| AC-03 | work | V-04 单代回执和实际行闭合，未配对、适配器异常、未通过均独立核算。 |
| AC-04 | review | 独立重算各端键与 69 格，抽查一个改名或未配对、一项真实成功和一项缺口。 |
| AC-05 | merge | 候选指纹及规范落地，同一输入交给两平台，单代记录不越权签收 M7。 |
| AC-06 | work | 交 1376、1377、1383 和 S3e 的平台键、样本与未验范围可重建。 |

## 8. 执行步骤

预定 `plan-1375-dev`，按仓内分组布局使用 `D:/autostack/.wt/lang-1375/auto-lang` 或宿主已关联的本案专树，已有树不重复创建。主检出更新本文件。登记 `D:/autostack/plan-artifacts/plan-1375/`，任务系统如有则沿用下列 ID。

- [ ] T-01 · work · 按三个时间点先建 A01/W3 两张身份表，核分母与历史路径（V-01，AC-01）。
- [ ] T-02 · work · 接 T-01，做键与状态变异、69 格、迁移表及范围检查，按 §5.4 先交各平台预清单和去重样表（V-02、06，AC-01、06）。
- [ ] T-03 · work · 接 T-01，复验 931、清点深度边界和历史债，给出单独修复决定所需输入（V-03，AC-02）。
- [ ] T-04 · work · 接 T-02、03 与已采用 A08/1377 工具，核候选增量，完成 Gen1 真实单代与反控（V-01、04，AC-01、03）。
- [ ] T-05 · work · 接 T-04，交可重建清单，在接收树核对摘要及差异，报告未决项（V-05，AC-02）。另按 §5.4 复算四条路径的身份与去重表并交双方（V-06，AC-06）。
- [ ] T-06 · review · 接 T-01～05。独立核原始输入、实际路径、反例与每项 AC，按 §7 的 AC-04 专查易误判处，独立核 AC-06 平台归属。记录遗漏、未解项、格式和告警、SD 范围及复审提交。有缺口退回对应任务。
- [ ] T-07 · merge · 接 T-06。按 AC-05 验冻结并集与交接，核主线采用身份、规范、归档和链接，按 AGENTS 处理材料、登记、守卫扫描与专树。按批量台账核是否到期，单实例错开其他 Agent。

## 9. 复审记录

2026-12-17 · stage: new · PLAN-1375 r1 · outcome: pass · next: work（T-01 先清 W3，最终增量等待候选）。仅完成规划核查，未建实施树，V 项、独立复审和合并均未执行。执行时按 [§4 交接格式](../guides/m3-wave45-execution.md)记录各轮实测、首败和未验项。

2026-12-17 · stage: new · PLAN-1375 r2 · outcome: pass · next: work（先按新键清点 W3，保留原选版依赖）。用户批准 M3.5 并行。基于 b18d7d97e5 增补 §5.4、V-06、AC-06 与 T-02/05/06，保留 r1 原验收与任务数。原未执行，未复用结果。

2026-12-17 · stage: handoff · from PLAN-1373 r1（交付 `784ad3ea8b` / 合入 `652bc3a5a6`，正式复审 final pass）· outcome: received. **D-1368-01 已关闭**：真实时钟负低字基线（epoch_ms 1797515906398，hi=418，lo=-2075390626）使两消费者得 -8 / 9040；修正后两处谓词均为高字 `hi>0` + 真实 `clock_close`，低字全部位型合法。固定 `hi=1` 的 `lo`=0、1、2147483647、-2147483648、-1 按 `((hi as u32 as u64)<<32)|(lo as u32 as u64)` 复原为 4294967296/4294967297/6442450943/6442450944/8589934591 并全部通过（1293 / 9140）；`(0,0)` 与负高字仍拒绝；真实读取、真实 close、句柄负控与后继逻辑保留。完整 `ace-stdlib-full` 23/23 PASS（23 zero-dep AVRS + AVC 21 modules），冻结并集 `ace-abi` 454/454、`ace-stdlib-full` 23/23、`ace-av` 2606/2606（1 原 ignored 排除）、`ace-foreign-contract` 70/70 共 3153/3153 PASS，空窗复跑同绿；只 Windows x64，Linux/WSL 按裁定不在 Windows 执行。证据与命令折入 [PLAN-1373 归档 §9](../plans/archive/1373-m3-ffi-callbacks-and-clock.md#9-复审记录) 与 [正式复审](../reviews/plan-1373.md)，规范见 [LFM-16](../specs/auto-test-case/language-feature-matrix.md) 与 [callback boundary](../specs/auto-abi/resource-and-callback-bridge.md)。

## 10. 待澄清事项

新增类型深度限制由语言负责人决定，金样包含哪些运行时由 A2R 负责人决定。若影响当前承诺则明确阻塞对应签收。未获裁定不得变更支持范围。
