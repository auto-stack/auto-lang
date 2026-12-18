---
plan_id: PLAN-1375
status: archived
feature_name: M3 W5 A09a · 语料差集、历史债务与 Gen1 对账
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-18
plan_revision: 2
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-ac, auto-a2r]
current_step: 7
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

PowerShell 7、Rust、AutoDown、JSON/JSONL、AAC Gen1 工具。 采用本仓锁定的工具链与 [固定测试组](../../../scripts/test-groups.toml)。复用已注册测试和真实产物，新增夹具在 §5 标为拟增。

## 4. 需求分析与背景调查

依据 [Design 78 §11](../../design/78-v06-aace-and-product-architecture.md#m3-wave5)、[A09a 主排期](../../design/strategy/v06-m3-wave45.md#a09a)、[规范总览](../../specs/overview.md)及[作者规范](../../specs/auto-test-case/feature-organized-corpus.md)、[1352](../archive/1352-m3-language-feature-matrix.md)、[1353 §6～7](../archive/1353-m3-aac-corpus-reconciliation.md)。规划基面 `bd3845a36f`，实测另记采用提交。

A01 是 46 文件、737 Case、2784 检查。A02 同期 648 必验，510 PASS、18 FAIL、120 named_gap、89 excluded、0 adapter_error。W3 合入后从 47 文件静态读到 816 个唯一 Case、3088 处检查，其中 346 个 #ignore。启用 AV 748、直接 AC 633、A2R 665。该快照供找差异，正式结果取工具发现。

**前置与分工**　T-01～03 可立即独立清点。T-04、05 最终轮接 1370～1374 的采用内容和 1377 早交的制备工具，按[同版顺序](../../design/strategy/v06-m3-wave45.md#freeze)与 1376/1377 约定候选。主写清单和差异汇总，不改语言实现或刷新金样。 按[共享文件顺序](../../design/strategy/v06-m3-wave45.md#writers)办理。用户已授权本轮设计与立项，分派实施后仅在 auto-lang 本案范围工作。其他仓只读核对，需改动时交责任仓。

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

按 [Design 83](../../design/83-spark-native-linux-and-arm64.md#identity) 和 [M3.5 分工](../../design/strategy/v06-m35-delivery-roadmap.md#writers) 办理。保留原 suite/case/check 主键，另建构建与执行记录。运行键至少含版本、宿主、输出三元组与 ABI、执行机架构、后端及运行配置。窗口协议只用于图形消费者。Windows 原生、Windows → Aunix、Spark 原生、Spark → Aunix 四类来源分别记。用 1078.baseline-value 和 1085.multifile-call 演示同一键在多台机器的投影。跨构建源重放不增加同一目标的语义分母。已有 69 格仅描述三后端承诺，切勿乘平台数推定实跑。ARM 未接入时给 1383、1384、S3e 留未验列与重建输入。

**合入交接**　把候选提交、重建命令、哈希、各端合计、变化键与例外表写入 §9 和矩阵。交 1376、1377、1378 同一提交。后继须能在本案材料清理后重建。 同步[总表](../../design/strategy/v06-m3-delivery-roadmap.md#wave-5)与[本案排期](../../design/strategy/v06-m3-wave45.md#a09a)的状态、提交和归档链接。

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

在本案专树按[执行指南](../../guides/m3-wave45-execution.md)第 1 节设置 `$plan = 1375` 和独立新轮次 `$P`。以下为清点和冻结。默认 target 位于专树。若本树使用已登记的外置 target，按实际产物路径调整。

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

确认冻结测试实际执行 1 条且 `current/cl-corpus-manifest.json` 存在。先把发现结果交两平台。按 [1353 §6 V-02](../archive/1353-m3-aac-corpus-reconciliation.md) 在同一专树会话准备独立 Gen1 工具。`$run/gen1` 必须尚不存在。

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

逐行核 `gen1-cl-rows.jsonl`、`gen1-cl-receipt.json` 与冻结表。按[指南 §3](../../guides/m3-wave45-execution.md#gates)分别准备执行 `case-a2r-owned-temporaries-931`，及已设置 `AAC1053_GEN1_DIR` 后的 `case-aac-gen1-language-parity`。显式 Gen1 检查数与单代矩阵分列。完整回放与其他 Agent 负载错开，Windows 排除 Linux/WSL。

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

- [x] T-01 · work · 按三个时间点先建 A01/W3 两张身份表，核分母与历史路径（V-01，AC-01）。
- [x] T-02 · work · 接 T-01，做键与状态变异、69 格、迁移表及范围检查，按 §5.4 先交各平台预清单和去重样表（V-02、06，AC-01、06）。
- [x] T-03 · work · 接 T-01，复验 931、清点深度边界和历史债，给出单独修复决定所需输入（V-03，AC-02）。
- [x] T-04 · work · 接 T-02、03 与已采用 A08/1377 工具，核候选增量，完成 Gen1 真实单代与反控（V-01、04，AC-01、03）。
- [x] T-05 · work · 接 T-04，交可重建清单，在接收树核对摘要及差异，报告未决项（V-05，AC-02）。另按 §5.4 复算四条路径的身份与去重表并交双方（V-06，AC-06）。
- [x] T-06 · review · 接 T-01～05。独立核原始输入、实际路径、反例与每项 AC，按 §7 的 AC-04 专查易误判处，独立核 AC-06 平台归属。记录遗漏、未解项、格式和告警、SD 范围及复审提交。有缺口退回对应任务。
- [x] T-07 · merge · 接 T-06。按 AC-05 验冻结并集与交接，核主线采用身份、规范、归档和链接，按 AGENTS 处理材料、登记、守卫扫描与专树。按批量台账核是否到期，单实例错开其他 Agent。

## 9. 复审记录

2026-12-17 · stage: new · PLAN-1375 r1 · outcome: pass · next: work（T-01 先清 W3，最终增量等待候选）。仅完成规划核查，未建实施树，V 项、独立复审和合并均未执行。执行时按 [§4 交接格式](../../guides/m3-wave45-execution.md)记录各轮实测、首败和未验项。

2026-12-17 · stage: new · PLAN-1375 r2 · outcome: pass · next: work（先按新键清点 W3，保留原选版依赖）。用户批准 M3.5 并行。基于 b18d7d97e5 增补 §5.4、V-06、AC-06 与 T-02/05/06，保留 r1 原验收与任务数。原未执行，未复用结果。

2026-12-17 · stage: handoff · from PLAN-1373 r1（交付 `784ad3ea8b` / 合入 `652bc3a5a6`，正式复审 final pass）· outcome: received. **D-1368-01 已关闭**：真实时钟负低字基线（epoch_ms 1797515906398，hi=418，lo=-2075390626）使两消费者得 -8 / 9040；修正后两处谓词均为高字 `hi>0` + 真实 `clock_close`，低字全部位型合法。固定 `hi=1` 的 `lo`=0、1、2147483647、-2147483648、-1 按 `((hi as u32 as u64)<<32)|(lo as u32 as u64)` 复原为 4294967296/4294967297/6442450943/6442450944/8589934591 并全部通过（1293 / 9140）；`(0,0)` 与负高字仍拒绝；真实读取、真实 close、句柄负控与后继逻辑保留。完整 `ace-stdlib-full` 23/23 PASS（23 zero-dep AVRS + AVC 21 modules），冻结并集 `ace-abi` 454/454、`ace-stdlib-full` 23/23、`ace-av` 2606/2606（1 原 ignored 排除）、`ace-foreign-contract` 70/70 共 3153/3153 PASS，空窗复跑同绿；只 Windows x64，Linux/WSL 按裁定不在 Windows 执行。证据与命令折入 [PLAN-1373 归档 §9](../../plans/archive/1373-m3-ffi-callbacks-and-clock.md#9-复审记录) 与 [正式复审](../../reviews/plan-1373.md)，规范见 [LFM-16](../../specs/auto-test-case/language-feature-matrix.md) 与 [callback boundary](../../specs/auto-abi/resource-and-callback-bridge.md)。

2026-12-18 · stage: work · PLAN-1375 r2 · outcome: started · next: T-01（先冻结 A01、W3 与三端分母；最终增量待 A08/1377 采用提交）。实施树 `D:/autostack/.wt/lang-1375/auto-lang` @ `plan-1375-dev`，基线 `a223ab6670c5dc5741b730dd1e4cadb6fb9f6854`；材料范围 `D:/autostack/plan-artifacts/plan-1375/`。T-04/T-05 最终候选依赖仍在执行的 1372/1374 与尚未实施的 1377，先做无交叉的 T-01～T-03。V 项、独立复审与合并尚未执行。

- 2026-12-18 · stage: work · PLAN-1375 r2 · T-01 pass（V-01/AC-01 的 A01、W3 两时间点）。工具 `target/debug/auto-case.exe` SHA-256 `f6cb8162a5790e093aa9a2a3ce4230839f81dd9d30573f45beb862514cb22e27`（`cargo build --locked --offline -p auto-lang --bin auto-case`，专树构建 169.173s，exit 0）；Rust/Cargo 1.98.0（`88d9e12ae` / `797e8a9bc`），nextest 0.9.138（`fc97e97bb`），Windows x64 MSVC。以 `git archive` 将两个提交的 `crates/auto-lang/test/cases` 导出到独立根，再由本工具 `identity-inventory`（`test-case-inventory/2`, `scope=discovery`, `executed=0`）和 `migration-inventory --schema-version 2`（`autolang.case-migration/2`）只读投影；A01 `3bf500cf35e2a857722fdb716b69347e36bdd2de` 导出 tar SHA-256 `103bc23c1d5d105cff18265f24d1f2d46696d959910bc587a457f3d79ea293`、W3 `bd3845a36f5fad5766e15f867fb094d60b98d9df` 导出 tar SHA-256 `c9f01f64c4c562dd00743009587690368bfb4f63b134dd2f591f38652cad5577`。**A01**：suite SHA-256 `40a0fa58…5badb`（2764 B），46 文件 / 737 唯一 Case / 2784 唯一检查（RUN 2438 / SKIP 346）；AV RUN 649、直接 AC RUN 551 + SKIP 115、A2R RUN 565、A2PY RUN 644 + SKIP 2、Gen1 RUN 29。**W3**：suite SHA-256 `93906970…c66cc`（2814 B），47 文件 / 816 Case / 3088 检查（RUN 2742 / SKIP 346）；AV RUN 748、直接 AC RUN 633 + SKIP 115、A2R RUN 665、A2PY RUN 667 + SKIP 2、Gen1 RUN 29。逐行键唯一、每个 `case_file`/`case_file_sha256` 和声明输入路径均在独立导出根内且存在（共同外部输入 `ace-m2/python-1137/pyops_1137.py` 在导出内）：`t01_audit.py` 全断言通过，摘要 `t01-summary.json`（SHA-256 见旁置文件）与 `a01|w3/{identity,migration-v2}.json` 保留于材料目录。两次身份/迁移投影耗时 A01 8.981s/7.946s、W3 14.195s/10.101s，原始退出均 0；历史工具与当前工具分开，不把当前工具结果冒作历史工具原输出。下一步 T-02。

- 2026-12-18 · stage: work · PLAN-1375 r2 · T-02 pass（V-02、V-06；A01→W3 为历史差集，尚非最终候选）。**全外连接** `(suite,case,check)`：2784→3088，新增 304 行（新增检查涉及 103 个 Case ID，其中 79 个净新增 Case、24 个既有 Case 新增检查；Case 总数 737→816 = +79）、删除 0、语义变化 4、仅上下文变化 1123。4 个语义变化键均为 `av.parity.1346.length-prefix-stays-rejected` 的 `av`/`ac-direct`/`a2r`/`a2py` 行：源 SHA 不变，`completion` 由 `parse/source.unsupported` 改为 `success`，`expected_exit` 由空改为 `1`/`1`/`0`/`0`、oracle/check SHA 相应更新，归 PLAN-1354；另一 1123 行仅文件 SHA/span/`contract_sha256`（整案契约因兄弟检查新增而变）变化，不冒作语义改动。逐提交只读快照（10 个 first-parent 语料提交，source-bound inventory）给新增行/被触及 Case 的归属（数字为新增行/被触及 Case ID，不是净新增 Case）：1354 +75/+31（+4 语义变更）；1358 +57/+19；1359 +32/+8；1360 +1/+1；1362 +42/+14；1363 +42/+14（`25050d0440` +39/+13，`c3dffdbd20` +3/+1）；1364 +27/+9；1365 +20/+5；1368 +8/+2；总计 304 行/103 个被触及 Case。`t02_reconcile.py`、`a01_to_w3_delta.json`、`snapshots/{manifest,attribution}.json` 留存可重放键表。**V-02 变异**（W3 副本、目标键 `language/av.parity.1078.baseline-value/ac-direct`）：原件自检 0 错；删一键→`MISSING_ROW`，重复一键→`DUPLICATE_ROW`，替换该预期成功行 oracle SHA→`ORACLE_SHA256_MISMATCH`，RUN→SKIP→`STATE_MISMATCH`+`DECLARATION_MISMATCH`，四次均只指出该键，原件保持对账通过。**69 格**（`imports-globals.case.ad` 23 Case × `{av,ac-direct,a2r}`）：47 RUN（AV 23、AC 10、A2R 14）+13 AC SKIP+9 A2R UNDECLARED，总计 69；A2PY 23 RUN、Gen1 2 RUN、legacy VM 1 SKIP 另列不并入。删一格 `multifile-call/av`→RUN 46/SKIP 13/UNDECLARED 10；把未声明的 `list-global/a2r` 伪标 RUN→RUN 48/SKIP 13/UNDECLARED 8。**迁移表**：`language/migration/legacy-map.tsv` SHA-256 `3a0c303bbc93ab0e5196240e2459765f5e1bef36687c5f1b1cf1070bb283f5e5`（A01/W3/当前基点相同）；572 条非注释物理行重拼为 562 条 12 列逻辑记录（第 102/116/120/123 行 4 条内嵌换行），原身份键无重复，旧 ID/check 562 条均非空；17 条旧路径在 A01 树内，另 530 条在 PLAN-1318 退役前父树 `c5bdd80c9381844874e4d4e36fd7029acb627337` 内；15 条未找到（8 条非路径 `legacy L-*` 标签+7 条较早改名/退役路径）。490/562 的 `canonical_case_id` 直指 W3 公共 Case；30 条指向 3 个真实 Rust AV 并发测试模块（`av.parity.1131.public-types`×14、`av.parity.1121.map-set`×15、`av.parity.1120.generic-list-hof`×1）而非公共索引键；其余 42 条为非单目标描述/`-`/非 Case `av` 占位，不伪装成已配公共检查。当前的 346 个 SKIP 已分桶：历史 AVM 229、Python `PLAN-1164` 67、`legacy-native-library` 54（54 个唯一 Case，旧 ID 54/54 在迁移表）。**V-06/§5.4**：`platform-prelist.json` 以 W3 真实发现建立 3088 个唯一源键 × 4 个来源类（Windows 原生、Windows→Aunix x86-64 musl、Spark 原生 AArch64、Spark→Aunix）=12352 个声明投影行；全部 `observed_runs=0`、`UNVERIFIED`，不得乘成实跑分母；两个样本 `av.parity.1078.baseline-value`/`av.parity.1085.multifile-call` 各三端取描述符，24 行去重样表说明同源语义分母仍各一而运行记录按平台/config 分列，窗口协议不用于语言样本。合成 schema 控制（明确不入证据）正控合法；对换 Windows/Windows→Aunix 输出 triple/ABI/format/arch→两 prep_id 精确报 `OUTPUT_IDENTITY_MISMATCH`；删 `run.exec_host_arch`→精确 `MISSING_RUN_KEY_FIELD run.exec_host_arch`；加一份新 prep_id 的同目标制备→语义键仍 1、制备记录 2、执行证据 0/全 UNVERIFIED。列表与摘要 SHA-256 见 `t02-platform-summary.json`。另按 Case 反查声明：816 个 Case 中 AV 声明 748、直接 AC 声明 746（633 有 RUN、115 有 SKIP，2 个 Case 同时有 RUN 行和 SKIP 行，按行不计 Case 数）、A2R 声明 665、A2PY 声明 669（667 有 RUN）、Gen1 29；AV 未声明的 68 个 Case 全部是历史 FFI/C 标准库，AC 未声明 70=该 68+2 个旧权限 AV-only；A2R 未声明 151=67 个 Python 脚本 +2 个旧权限 +68 个历史 FFI/库 +14 个现代边界（9 modules、2 async、2 C-provider FFI、1 owned-text borrow），逐项保留在 `commitment-coverage.json`，不把未声明计 PASS。**T-02 交接发现**：30 条 AV Rust 模块目标需由 A2R/AV 与 1375 最终交接明确保留为 Rust 测试去向或补公共套件映射，不能计公共检查；矩阵中 `D-1347-01/02`、`1369` 已闭项与 `A07d` 过期分派已在专树清理，待 T-05 随候选复核。下一步 T-03。

- 2026-12-18 · stage: work · PLAN-1375 r2 · T-03 pass（V-03 的独立组复验、深度边界与历史债输入）。**931 原组**：专树 `cargo t case-a2r-owned-temporaries-931 --prepare-only --out .../prepare` exit 0，整个 cargo t 命令 497.146s（driver 报告准备 493.899s，含 `a2x-worker` release 构建）；随后 `--run-prepared .../prepared.json --out .../final` exit 1（gate false），driver 0.993s、invocation 0.848s、子进程 643.407ms、总命令 1.493s，executed=5 全 FAIL；五条逐例 562/561/553/571/570ms。每条 `main.rs` 与 `generated.rs` 的字节/SHA 均与各自 `golden-*-931` 一致；每条 `a2x_runtime.rs` actual 22,975 B / SHA-256 `1400e697…`，golden 7,216 B / `7ba09969…`，首个差异字节 308；每条 `manifest.json` 只差 `files[a2x_runtime.rs].sha256`（actual SHA-256 因 case 而不同，其它字段全同）。这是 D-1361-01 真实复现、不是旧记录失效或无行为证据：发射主体的 main/generated 未漂，漂移集中在共享追加运行时及其 manifest 登记；`rt.rs` 当前 157,037 B，最近改动 `0dd7f87635`（2026-12-10）。金样/门槛/`rt.rs` 零改动；`ace-a2x` 的 Rust 套件本轮未重跑，不把 2026-12-16 的 710/710 当本轮结果。按 §5.2 交 A2R 负责人单独立项，保持 D-1361-01 OPEN，关闭判据改为/保留“裁定过滤无关运行时注入或按冻结语义刷新金样并实跑原组 5/5 PASS，再于隔离 Rust 套件交叉核真实行为”；证据 `run-01/{final,931-replay-summary.json}`。
- **深度 D-1346-01**：源绑定临时 crate 的探测二进制（SHA-256 `b5f185437c89da43e5c3ab596c01e70f8c0475a9475d33b67cf60012407caaf7`，`cargo build` 76.568s）经 `parse_program_with(SourceProfile::Auto)` 真实统一 CST 入口在独立子进程逐深度探针；每深度一进程、首次非 OK 即停止该系列，PS 侧未在宿主重演崩溃。合法浅层 13 例（`[]T`、`List<T>`、两者交替混合，depth 1/2/4/8/32）全 `OK` 且 `type_depth` 与输入嵌套一致；7 条坏定界符均受控 `DIAG code=source.syntax`（缺 `>` 到 EOF span 39..39、额外 `>` span 20..21、`List<int]` 40..40、`[]` 缺元素 11..12、`[int` 未闭 11..12、嵌套缺 `>` 45..45、混合冲突 42..42，均无崩溃）。扫描：`[]T`/交替混合到 8192 包层仍 `OK`，12288 分别在 2.989s/10.237s 以 Windows `0xC00000FD` 退出（stderr `thread 'main' has overflowed its stack`）；`List<T>` 6144 仍 `OK`、8192 在 3.756s 以 `0xC00000FD` 退出；1024 三写法均 `OK`。探针 PE 主线程栈 reserve `0x2000000`（仓库 `.cargo/config.toml` 的 `/STACK:33554432`），故历史 3072～4096 层的栈溢出阈值依赖当时栈头，不是稳定阈值，但“无类型深度上限、真实栈溢出”仍成立。代码核对：`cst/project.rs::classify_word_at` 对 `[]T` 递归 `classify_storage_word`，`project_generic_ty`→`classify_ty_arg` 对 `List<T>` 递归，无类型嵌套计数；`FrontBudget.max_parse_depth=1<<20` 是语法栈预算，`type_interner::MAX_TYPE_DEPTH=64` 只限 `PortableType` 编解码/source-query facts，都不是本解析链守卫。**决定输入**：适用入口 `parse_program_with(Auto)`（含参数/返回类型位）；兼容范围须由语言负责人裁定是否覆盖 `[]T`/`[N]T`/`List<T>`/`?T`/tuple/fn 类型及深度单位；现不设阈值、不改实现，待现有限制类型深度兼容边界与诊断位置后单独立修复案。证据 `depth-probe-results.json`/`depth-probe-summary.json`，并在 KNOWN-DEBT D-1346-01 追加实测。
- **历史债与范围**：W3 的 346 SKIP 由 229 条历史 AVM（AV 阶段暂缓）、115 条直接 AC（113 ac-direct +2 ac-native）、2 条 A2PY C-provider 组成；115 条直接 AC 中 67 条 Python `ruling (PLAN-1164)` 与 48 条具名前端/布局缺口（18 backend.lowering、11 frontend、8 frontend parse、5 runtime-value、2 unsupported.place、2 instruction、2 C provider、1 sched.value、1 admit.mir）逐桶保留，不降级 PASS。历史 AVM 229 的 54 条 `legacy-native-library` 全部 54/54 旧 ID 映射在案；67 Python、54 ff native、14 foreign、其他 legacy 分列；69 格仍独立成立。复核 D-1346-01/D-1361-01/D-1371-01 各保持 OPEN 并按实际证据更新负责人/影响/重验条件；D-1371-01 仍是 `ac-direct` 具名 SKIP、不改合约；D-1144-01 残余与 14 个现代 A2R 未声明边界保留在矩阵/覆盖审计。新增 traceability 债 **D-1375-01** 记录 legacy-map 30 条非公共目标/4 条内嵌换行/15 条旧路径残差，owner AV/A05，须裁定后再闭合；不把未配对写成已匹配。专树已按证据清理 `D-1371-01` 对应矩阵过时分派、`D-1347-01/02` 旧交办和 `A07d` 的 Windows 文件路径网络旧状态；T-05 仍要按最终候选复核。

- 2026-12-18 · stage: work · PLAN-1375 r2 · **T-04 预登记（非冻结候选，不计 V-04/AC-05）**：在 `plan-1375-dev` 当前 `bf62370cce`（A08 1372/1374 尚未采用、1377 工具未交）做预演，导出 tar SHA-256 `f5e8f24a36ac34802355deb9330fabb4f91923ea947815128a589f16adbc287e`，`auto-case` identity 5.310s、migration v2 5.148s（exit 0）。W3→预登记：816→820 Case、3088→3100 检查；+12 行/4 Case、0 删除、0 语义/预期变化、183 行仅上下文变化（`av.parity.1370.*` 四例各 +av/+ac-direct/+a2r，二例 AC 为带因 SKIP，其余 RUN）；视图 AV 752、AC 635 RUN+117 SKIP、A2R 669、A2PY 667、Gen1 29。证明当前 A08 语料增量仅为 PLAN-1370 改变；待 1372/1374 复审采用并合入、1377 早交工具后，必须换最终提交重取身份，不把本预演 HASH 充候选签收。材料 `t04-00/preflight/`.
- 2026-12-18 · stage: work · PLAN-1375 r2 · **Gen1 入口预演（仍为非最终证据，不充 V-04）**：在预登记导出语料上 `cargo test --locked --offline -p auto-test-cases --lib ac_gen1::tests::gen1_cl_corpus_freeze -- --ignored --exact --nocapture` exit 0、32.056s、1 test passed、`rows=820 required=751`，生成 `current/cl-corpus-manifest.json`（255,723 B）；随后按计划 §6 在专树执行 runtime-release 两库（3.1s，已缓存）、`prepare-av-providers`（累计 59.4s）、`ace-aac-bridge`（累计 104s）、`gen1-worker`（累计 129.6s）、`prepare-gen1`（累计 416.326s）全部 exit 0，产出 `aac1053-gen1.exe`（568,832 B）、`aac1053-compile.exe`（6,788,096 B）、bridge/worker、四份 manifest 与 `ace_typed_entry_runtime.lib`。仅证明入口与命令在预登记语料上可用，最终采用提交后仍须全部重跑并保留首败/实际行；材料 `t04-00/preflight/gen1*`。
- 2026-12-18 · stage: work · PLAN-1375 r2 · **1374 已采用，部分同步**：master `8e550884fe`（`Merge plan-1374`）已合入 `plan-1375-dev`，合并提交 `4aa8ba585c`；`KNOWN-DEBT` 与矩阵仅两处文本冲突，均已保留 master 最新内容及 1375 的 `D-1375-01`/`D-1371-01` 记录，工作树 clean。`8e550` 未改 `crates/auto-lang/test/cases/language`/suite，1375 预登记语料计数（820/3100）未因 1374 采用变化（正式最终仍需换合并后提交重取身份）。`1372` 独立复审判 `needs_fix` 回 `executing`（F-01 写回/释放先后与 SD 方向、F-02 矩阵计数/旧 OPEN 文字、F-03 簿记；新增 `13_errors` 行待修复后为新采用候选），`1377` 仍未建实施树；T-04 继续等待 1372 修复采用与 1377 工具，不能冻结。
- 2026-12-18 · stage: work · PLAN-1375 r2 · **1372 修复分支预演（非冻结）**：只读导出 `plan-1372-dev@2cdd1b5c8c`（`fix(av): commit mut writeback before unwinding locals` 尚未复审/合入），预检身份 47 文件 / 821 Case / 3104 检查；W3→该分支 +16 行（4 个 Plan-1370 例共 12 行 + `av.parity.1372.cross-call-finally-cleanup` 四端 4 行）/ +5 Case、0 删除、0 语义或预期变化；视图 AV 753、AC 636 RUN+117 SKIP、A2R 670、A2PY 668+2 SKIP、Gen1 29，与 1372 复审 F-02 预期计数一致。预演只能确认对账脚本/计数，不作为最终采用证据；1372 还在实际运行 `final-03` 验证并待复审。
- 2026-12-18 · stage: work · PLAN-1375 r2 · **1374 采后重编/再预演（非最终）**：机器空窗时在 `plan-1375-dev@4aa8ba585c`（已含 1374 合并）重建 `auto-case`，exit 0、10.423s，新工具 SHA-256 `1f28559f69f092ef747cb67e991d761f271be5edce2503d10fea7bce75e6fd9a`；导出 tar SHA-256 `4bbd40d8b1403b68435dad3363c34bd255d4499ac506167d5329f9e6a059032f`，identity+migration 9.508s 双 exit 0：47 文件 / 820 Case / 3100 检查，W3→此点仍为 +12 行/4 Case、0 删除/0 语义变化，视图 AV 752、AC 635+117 SKIP、A2R 669、A2PY 667、Gen1 29。证明 1374 采用后代码面可构建且未改候选语料分母；最终仍须随 1372 采用后重取最终提交。

2026-12-18 · stage: handoff · from PLAN-1374 r2（交付 `546491ea83` / 合入 `8e550884fe`，正式复审 final pass）· outcome: received. 接分端异步终态能力表与平台无关次序（L-06 未交保留）：AV 宿主 `CancelFlag`/墙钟、登记与 port 回收；AC 直接 PE 256 槽有限超时/取消底层能力与语言入口未接的区分；A2R `Condvar::wait` 与 A2C SRW 无限等待、不读 `cancel_flag`；受理后非零失败不提交成功输出且不成为语言 catch（`Trap(ForeignStatus)` / `AutoTrap::Foreign` / `exit 70`），干净提交拒绝只回收未移交资源。可复用源为 `crates/abi/tests/cases/ffi_3b_slice_async_parity_1310.rs` 的 V03/V06 受控 Win32-event/C harness（21×2=42、重复完成、A/B 迟到 999 vs 44、generation 复用、15ms timeout `-2147483641`、`abort_submit`）；V-06 Windows receipt 负控见 [正式复审](../../reviews/plan-1374.md) 与 [归档计划](../archive/1374-m3-async-ffi-terminal-states.md)。L-06 分项表在 [FFI 能力表](../../specs/auto-abi/ffi-capability-gap-audit.md#53-plan-1374-分端异步终态实测表win64-x64)；无 Linux/AArch64 实测，不得复制 Windows 结果。1372 handoff 同时到达（语言错误、资源、预算、取消不混入 catch）。

2026-12-18 · stage: handoff · from PLAN-1372 r1（reviewed `a2e82507f4` / 复审 final pass / 合入 master `5c3f0d1b2f`）· outcome: received. 共享作者新增 `av.parity.1372.cross-call-finally-cleanup`（`13_errors/catch-finally.case.ad`，四端各 1 检查行）。最终 identity-inventory：47 `.case.ad` / 821 Case / 3104 声明检查行；AV 753 RUN、直接 AC 636 RUN+117 带因 SKIP、A2R 670 RUN+2 未声明、A2PY 668 RUN+2 SKIP，Gen1 29；13_errors 四端各 25 PASS。D-1145-05（AV 跨帧 mut 写回）与 D-1163-02（1084 脚本行收束五行）已 CLOSED；D-1372-01 仍 OPEN，仅指 fixed-tests 对 `tools=[]` 的 case suite 缺 case-parent 绑定、官方 11-entry 合并 manifest 不能一次回放，owner/关闭条件见 [KNOWN-DEBT](../KNOWN-DEBT-AND-RISKS.md) 的 D-1372-01。最终 AV/AC/A2R/A2PY 证据与 1084 原脚本/单字符变异收据见归档计划 [1372 §9](../archive/1372-m3-error-unwind-and-writeback.md#9-复审记录)；请 1375 最终候选按采用提交重取身份，不把 1372 的 `final-04`/`merge-01` 计数当作最终冻结值。

- 2026-12-18 · stage: work · PLAN-1375 r2 · **T-04 候选预冻结（A08 最终主线，仍待 1377 工具）**：1372 已归档为 `archived`（最终复审 final pass，主线 `dabf7dd342`），1374 已归档。1375 专树已再次合入主线，合并提交 `8ddc129abe`，clean。重编 `auto-case` exit 0、13.845s，工具 SHA-256 `9275a2c4a8ef8b8af2914d9ccb2b0e5e717510ea7d57bb3f7e0e5481e4e1dea2`。以 `dabf7dd342e74db0505009b7934103ac8cad510c` 导出 tar SHA-256 `65df7b0c896e2b06bf07a47bc4b8ede56e744265f72da83b7cfdb8c0a8df589b`，identity+migration 9.695s exit0：47 文件 / **821 Case / 3104 检查**；W3→此点 +16 行 / +5 个净新增 Case（1370 四个 12 行 + `av.parity.1372.cross-call-finally-cleanup` 四端 4 行）、0 删除、0 语义变化；A01→此点 +320 行（涉及 108 个 Case ID，其中 84 个净新增 Case、24 个既有 Case 新增检查；737→821 = +84）、4 语义变化。视图 AV 753、AC 636 RUN +117 SKIP、A2R 670、A2PY 668+2 SKIP、Gen1 29；suite SHA 仍 `93906970…`。identity SHA `e592119c…`、migration SHA `27649413…`，证据 `t04-01/prefreeze-dabf7/`。1377 当前已 `executing`（专树 `lang-1377`、T-01 开始），但尚无早交工具采用提交；待其交付后取最终含工具提交并重算工具/依赖指纹，T-04 才可签收，本预冻结不代替 AC-05。
- 2026-12-18 · stage: work · PLAN-1375 r2 · **T-04 pass（V-01、V-04；AC-01、AC-03）**。1372 最终 `archived`（reviewed `a2e82507f4`，合入 `5c3f0d1b2f`），1377 T-02早交 `2b9be23fde`（经其 clean worktree T-02 pass 后本专树合并）；最终候选代码提交 `9dc0f8c6756dd14bc13de62d4cf662f3c20bcdbf`（含 master `d7880cd505`、1377 工具、适配器归类 `9615f627ea`；tree `74f162e3…`）。重编 `auto-case` exit0 / 6.824s，工具 SHA-256 `55aac1ac68fc2c21c819c5e62b1533b57f1fb072098823d7b31f7dbb2a3a44b9`，tool binary built from same source at `target/debug/auto-case.exe`。以 `9dc0…` 导出 suite tar SHA-256 `ee79516e28528852eecbe3781c1f5f1e6929e0899baa6d7b5642713a63a65eff`；identity+migration exit0 / 10.004s：47 文件 / **821 Case / 3104 检查**；Cargo.lock `f5eecabe…24c1`，suite SHA `93906970…66cc`；AV 753、AC 636 RUN+117 SKIP、A2R 670、A2PY 668+2 SKIP、Gen1 29；W3→候选 +16 行/5 个净新增 Case、0 删除、0 语义变化，A01→候选 +320 行（涉及 108 个 Case ID，其中 84 个净新增 Case、24 个既有 Case 新增检查；737→821 = +84）、0 删除、4 语义变化。identity SHA-256 `4e3fe728e075601c4539210d2adfc07480f6e3c1b99303a7881967553468c364`、migration SHA `060d403be3fa3e97316364b2c12845c63ab69623a1133e36846ce16f46a663ea`，完整键表/审计 `t04-01/candidate-final/{candidate-audit.json,identity.json,migration-v2.json}`。**Gen1 单代**：最终候选 `gen1_cl_corpus_freeze` exit0、manifest 256,059 B SHA `d2522601…7b97`；runtime-release 0.246s、providers 9.475s、bridge 0.362s、worker 0.361s、prepare-gen1 258.211s，总272.511s（exit0，无 SKIPPED）。`gen1_cl_matrix_replay` exit0 / 1 passed，reused=0、executed=752，wall272.088s（测试278.53s）：**553 PASS / 50 FAIL / 149 named_gap / 69 no_paired_av_check / 0 adapter_error**；receipt SHA `21446e19…f8e1c`（929,930 B）、rows SHA `70fadaaf…60ea`（771,227 B）。A08-only 预冻结首跑 `552/50/147/3 adapter_error` 原样保留在 `t04-01/prefreeze-dabf7`；`legacy.99_idiom2.m07_ext_method` 的 compile 超时经隔离 `spec-methods.case.ad` 63/63 PASS 恢复 PASS；两条 `fmod/fmodf` 链接缺符号由 `9615f627ea` 归类为 `runtime/gen1.link.fmod/PLAN-1142` named_gap（不是 PASS，单测1 passed、隔离 float 2 PASS/1 FAIL/2 named_gap，登记 D-1375-02）。最终候选重跑 0 adapter_error；`ac_gen1_receipt::tests::` 11/11 PASS；`pinned_worker_` 首跑并发 fixture temp 碰撞保留首败，`--test-threads=1` 重放 2/2 PASS。固定组：`case-aac-gen1-language-parity` prep4.558s/run26.078s，29/29 executed PASS（348 SKIP、2727 NOT_RUN 另列）；`case-a2r-owned-temporaries-931` prep93.258s/run0.952s，5/5 FAIL 保持 D-1361-01（5/5 main/generated 等金样；runtime actual 22,975B=`1400e697…`、golden 7,216B=`7ba09969…`，manifest files[]差异唯一）。T-04 已知未通过：50 FAIL +147 既有 named_gap +2 新 runtime named_gap 进入差距，未称 PASS/认证。
- 2026-12-18 · stage: work · PLAN-1375 r2 · **T-05 pass（V-05/V-06；AC-02/AC-06）**。另一干净树由 `git archive 9dc0…`（clean-source.tar SHA `67c903e67d81f79b8f916ca8d663220f6a4f22610126e97cc63f6f5b31b0b980`、563,179,520 B）独立重建：`cargo build --locked --offline -p auto-lang --bin auto-case` exit0 / 69.937s，clean 工具 SHA `47384642c2045c72fc45fdd4ba7e976b838f5e37dde33570b4fbed547d47c070`；**显式报差**：与工作树工具 `55aac1ac…` 不同（重编路径不同），故不借 clean 工具冒充签收工具；clean 输出 `identity.json`（SHA `a1d055ed…`、8,275,944 B）与 `migration-v2.json`（SHA `92da1b9a…`、12,546,820 B）的原始 SHA 不同（suite_path/fixture_base/case_file/input_paths 51 条绝对根前缀），归一化路径后 3104×2 逐字段相等（normalized SHA `883fe643…`/`13ff432b…`），无源/预期摘要变化。证据 `t05-01/`。四路径重新复算：3104 唯一源键 ×4 =12416 声明格（AV 753、AC 753、A2R 670、A2PY 670、Gen1 29、legacy-or-other 229；RUN2756/SKIP348），全部 UNVERIFIED、各平台 observed_runs=0，owner 1376/1377/1383-84/S3e 保持；prelist SHA `1c436249…cba5`、rows SHA `0f5ed74d…8770`，V06 swap/缺执行机/重复制备 controls 均通过。候选指纹与增量已写 [AAC认证基线段6](../../specs/auto-ac/aac-certification.md)、矩阵（D-1375-02）；W3→候选身份差、1143六类116原身份(8 FAIL+108 gap不变)、最终50 FAIL/149 named_gap 分组、Gen1 与固定组实测见 aac-certification §6，证据根 `D:/autostack/plan-artifacts/plan-1375/auto-lang/`。D-1375-01、D-1361-01、D-1346-01 和 D-1375-02 仍 OPEN，分批交各 owner；未宣称三代认证。work 阶段完成，待 T-06 独立复审。

- 2026-12-18 · stage: review（final） · PLAN-1375 r2 · reviewer_identity: `review-1375` 独立子代理（只读证据复核）· reviewed_commit: `bd693c02b4f5ee45a5b1eedf3799796c88a612a0`（docs-only child of frozen code candidate `9dc0f8c675…`）· outcome: **needs_fix** · next: work 修复 T-04/T-05 的只读复核 finding。正式复审 [plan-1375.md](../../reviews/plan-1375.md)（docs-only commit `023fe1baf21abb41dfba78d619d9d9f8a941af5d`）。 **F-01** SD-02 把 1353 基线文件数误写为 1143 的 44，应 46 文件/737 行/648；**F-02** 原116桶写 8 FAIL+110 named_gap（=118），应 8 FAIL+108 named_gap；**F-03** `added_cases=108` 是新增检查触及的 Case ID 数，净新增 Case 737→821=84（A01→W3 737→816=79，非103）。三项均文档/簿记计数，产品代码、测试、回执与 T-05 重建证据不受影响；D-1375-02 归类被复审接受（仍非 PASS）。复审未跑重型回放，Windows x64 范围；T-06/T-07、AC-05 未过。

- 2026-12-18 · stage: review（final） · PLAN-1375 r2 · reviewer_identity: `review-1375` 独立子代理 · reviewed_commit: `2c0ef14e3a65c5ad2c7894effaf10b6a612405f7` · **outcome: final pass** · next: T-07 merge。focused re-review 核 F-01/F-02/F-03 已由 docs-only repair `2c0ef14e3a` 全解（1353基线 46文件/737/648 与1143 prior 44/715/624 分列；原116=8 FAIL+108 named_gap；A01→candidate +320行/108个被触及Case=84新+24既有、总数737→821 +84；A01→W3 +304行/103触及=79新+24既有、737→816 +79）；共享计划簿记已同步。无新 finding；冻结代码候选仍 `9dc0f8c6756dd14bc13de62d4cf662f3c20bcdbf`，自其起只有文档改动。正式复审 [plan-1375.md](../../reviews/plan-1375.md) 更新/最终绑定在 review commit `c9e16a99522b037f7a6d48b269404ba1757891ae`（docs-only）。AC-01..AC-04、AC-06 证据范围通过；AC-05、T-07、主线采用/归档/清理/接收方握手留给 merge；Windows x64 证据，不宣称 Gen2/Gen3/Linux/ARM/16平台或最终认证。

- 2026-12-18 · stage: merge（T-07） · PLAN-1375 r2 · **prepared/landed/canonical_verified**。最终 pass 绑定 reviewed commit `2c0ef14e3a65c5ad2c7894effaf10b6a612405f7`（其与代码候选 `9dc0f8c675…` 间仅文档变更；复审 review commit `c9e16a99522b037f7a6d48b269404ba1757891ae`）。合并提交 **`b53f9fb2db91d2a8f46249c1d448b52a426530ef`**（parents `66f02bff03a655c10c7f6953987fa43edb098f25` + `c9e16a9952…`）为 reviewed commit 后代；隔离 merge-stage 与主线 fast-forward 后 HEAD 一致。主线无关 WIP 未进提交、未重置。规范落地于 `docs/specs/auto-ac/aac-certification.md` §6、`docs/specs/auto-test-case/language-feature-matrix.md` D-1375-02 与 `docs/plans/KNOWN-DEBT-AND-RISKS.md`；`docs/reviews/plan-1375.md` 与 `docs/reports/plan-1375.md` 入库；A09a 路线图/排期改归档链接与交付事实。
- 2026-12-18 · stage: merge closeout · PLAN-1375 r2 · **cleaned**。清理前 plan-artifacts scope 实测 137,156 文件 / 12,574 目录 / 7,076,555,556 B，0 reparse point；先 `git worktree remove` 临时 merge-stage（14,770 文件 / 2,333 目录 / 550,523,327 B），再 `wt-guard.ps1` 输出 clean 后移除 `D:/autostack/.wt/lang-1375/auto-lang` 与归属本案组的 `auto-down` worktree、`git branch -d plan-1375-dev`、空组目录；最终 `Remove-Item` 删除 `plan-artifacts/plan-1375`（122,386 文件 / 10,241 目录 / 6,526,132,229 B），两测与总删除量对账一致，目录不存在。无 holds；计划 §9/复审/报告即折叠后的可重建证据，未将任何 OPEN debt 计 PASS。`.retention/policy.json` 的 deletes-at-merge 记录已刷新为 deleted-at-merge（no holds）。1375 非 10 倍数、非新里程碑，不触发 `cargo t all`；1376 从本归档交付接续。

## 10. 待澄清事项

新增类型深度限制由语言负责人决定，金样包含哪些运行时由 A2R 负责人决定。若影响当前承诺则明确阻塞对应签收。未获裁定不得变更支持范围。

- **T-04/T-05 外部前置（已解除）**：1372 已 `archived`、1374 已 `archived`，1377 T-02 早交 `2b9be23fde` 已入最终候选（其全案仍 executing；T-03 之后归 1377）；最终候选为 `9dc0f8c675`，T-04/T-05 完成并交 T-06 独立复审。候选的后续采用与归档由 T-06/T-07 处理，未签 1376。
- **D-1375-02 决策（T-04 新发现）**：Gen1 标量 float `%` 的 `fmod/fmodf` import 在 `NativeRuntime::None` 无支持库，不冒充 PASS；PLAN-1375 只做具名归类，交 PLAN-1142/AAC Gen1 native lane 与 M7 后继按 [KNOWN-DEBT](../KNOWN-DEBT-AND-RISKS.md) 关闭，关闭后重放原 752 必验。
- **D-1346-01 决策**：语言负责人须决定类型深度上限的兼容边界、预算单位、适用入口（至少 `[]T`、`[N]T`、`List<T>`、`?T` 及其混合嵌套）以及可接受的固定 1024 层兼容范围；1375 只给实测输入，不设阈值。若决定新增限制，应另立修复案并在声明/类型位递归入口加具名诊断与深度边界正反控。
- **D-1361-01 决策**：A2R `rt.rs`/931 金样维护方须在 1375 T-03 复验基础上裁定：过滤与 record-text 消费无关的运行时注入，或按冻结语义更新五个 `golden-*-931`/manifest；须在原组 5/5 真实 PASS 后，再由隔离 Rust 套件核行为，不以一组绿替换另一组。未修前该组保持 FAIL、D-1361-01 OPEN。
- **D-1375-01 / legacy-map 决策**：AV/A05 测试语料维护者须逐条裁定 30 个 Rust-AV-only 目标、4 条内嵌换行记录和 15 条不可定位旧路径的最终规范；可选择回指公共 Case/check 或写明 Rust-AV-only 人工 lookup，并保留旧 ID/oracle。该 traceability 债不阻止 W3 身份/69 格复核，但在 owner 关闭前不得声称 30 行已是公共检查。
