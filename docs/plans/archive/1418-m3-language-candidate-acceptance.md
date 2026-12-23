---
plan_id: PLAN-1418
status: archived
feature_name: M3 J01 · Windows 与 Aunix x64 语言候选签收
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-23
plan_revision: 2
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-ac, auto-a2r, auto-abi, stdlib]
current_step: 8
total_steps: 8
---

# [PLAN-1418] M3 J01 · Windows 与 Aunix x64 语言候选签收

## 0. 变更摘要

核对 D06 发行候选实际采用的语言版本，把 Windows 与 Aunix x86-64 的两份语言验收结论交给 [J03 联签](../1419-m3-joint-milestone-signoff.md)。本轮只授权在 Windows 取号、起草。尚未授权实施或签收。

## 1. 目标

确认同一批 Auto 源在 AV、直接 AC 和 A2R 上的结果、副作用、诊断与资源释放符合各自承诺。逐项说明旧证据能否沿用、哪些差异已复验、哪些仍阻止交付。另交标准库、P0 所有权、P1 确定性回收与 B10 对照结论。

## 2. 架构方案

auto-lang 主责。先从 A09、B10 还原候选清单，再按 D06 的实际输入锁定本次分母。Windows 与 Aunix 分别核对和补验，可与发行仓、auto-os 的 J02 安装态验收并行。J01 与 J02 共享候选身份，分别向 J03 交件。M3 沿用这三个责任项，不重复立平台案。

## 3. 技术栈

Git、PowerShell 7、Python 3、Cargo 固定组、`auto-case`、Windows x64 MSVC、Aunix x86-64 原生环境。获准后按 [AGENTS.md](../../../AGENTS.md) 建 `D:/autostack/.wt/lang-1418/auto-lang`、`plan-1418-dev` 与同组 auto-down。主检出只维护计划。登记 `D:/autostack/plan-artifacts/plan-1418/auto-lang/` 的负责人、用途、路径和在途状态，按轮次和平台隔离。不得用目录链接。

## 4. 需求分析与背景调查

依据[仓库总览](../../specs/overview.md)、[M3 六波路线 §2.1 与 W6](../../design/strategy/v06-m3-delivery-roadmap.md#wave-6)、[设计 78 §11](../../design/78-v06-aace-and-product-architecture.md#m3-wave5)、[设计 83 过渡安排](../../design/83-spark-native-linux-and-arm64.md#windows-acceptance)及[同版复验顺序](../../design/strategy/v06-m3-wave45.md#freeze)。勘查基面 `aec4456a87`。A01～A09 和 B10 已归档，D06 的正式采用清单尚待交付。

| 历史输入 | 已有证据与本次核对重点 |
|---|---|
| [1375 语料](../../reports/plan-1375.md)与 [1376 Windows](../../reports/plan-1376.md) | 原候选 `9dc0f8c675` 为 47 文件、821 Case、3104 检查。AV 752 通过及 1 次墙钟错误，隔离重放通过。直接 AC 636 通过，A2R 670 通过。各端跳过、缺声明和首次错误保留。 |
| [1377 Aunix](../../reports/plan-1377.md) | 最终交付 `e0b7ef36d1`，语言 2059 通过、0 失败、115 跳过，标准库 17/17。核原 67 个失败的修复、Python 环境和受检陷阱诊断。 |
| [1378 B10](../../reports/plan-1378.md) | `12b0d32d61` 的 x86-64 控制台有同源对照，桌面直接 AC 只定位到阻断点。旧版豁免仅按原记录适用。 |
| [1338 安全验收](../archive/1338-ace-memory-safety-acceptance.md)与[五仓修复复验](../../reviews/m3-quality-2026-12-19.md) | 1338 的 P0/P1 范围另接 1360、1361 的 A2R 交付。五仓复验只覆盖 F1～F8。M3.5 及后续变更按 D06 是否采用逐项判断。 |

上述 1375/1376、1378 旧候选可在本机解析，但均非勘查基面的祖先。[1401 的历史核对](../archive/1401-m35-windows-milestone-signoff.md)已记录同题提交的非文档差异。任务标题、相同退出值或计划已归档均不足以复用结果。

## 5. 详细设计

1. **冻结与追溯**　以[语言矩阵](../../specs/auto-test-case/language-feature-matrix.md)定位承诺，从[公共套件](../../../crates/auto-lang/test/cases/language.suite.ad)重新发现。按文件、Case、检查 ID、后端与配方比较源、兄弟文件、依赖和预期摘要。核对 Git 提交、锁、特性、工具、运行库、包、构建机、目标 ABI、执行机及系统代际。逐项列增删、改名、预期及适用性变化。旧提交不可得或输入等价性无法证实时重新制备、复验。
2. **分平台取证**　每项保留选择、实际执行、原始终态、复验、清理和责任人。跳过、未声明、未选、未执行、已批准差异分列。按相同输入和执行身份去重。Windows 只验本机，Linux 和 WSL 按裁定排除。Aunix 使用专用 x86-64 目标机，单列交叉制备与真实执行。ARM64、A2PY、AAC Gen1 不计入三端结果。
3. **差异回流**　按[债务表](../KNOWN-DEBT-AND-RISKS.md)复核 D-1346-01、D-1361-01、D-1371-01、D-1375-01/02 与新增差异，列明是否影响本期承诺、原始反例、负责人和重验条件。语义、金样和运行时修复交原生产者。候选变化时回到受影响的 A09 或 D06 步骤，通知 J02、J03 重核。未解决的必验失败不得签收。
4. **交付**　在 §9 和拟新增的 `docs/reports/plan-1418.md` 保存可重建命令、两端分母、结论、边界及证据摘要。向 M4 交语义与 AGE 样本，M5 交编译入口，M6 交 Rust 服务、成本与反例，M7 交 Gen1 差异及未配对项。完整自举认证留 M7。归档时更新 M3 总表 J01 与版本路线的实际状态。

### 规范增量

本案按现有合同验收，不新增语言、后端或平台承诺。无规范增量，三项规范影响字段保持空。若须改变合同，先由责任方确认并另行立项。

## 6. 测试设计

**以下均待执行。** 在获准后的专树中令 `$P` 指向本案登记的新轮次绝对目录。每条命令检查退出码及真实子项，保存首次失败。准备、发现、执行、清理和总耗时分列。

**V-01 · 候选与分母。** 用 `git merge-base --is-ancestor`、`git diff --name-status` 和逐文件摘要核对旧版、当前版及 D06 采用版。按[1375 §6](../archive/1375-m3-corpus-and-gen1-reconciliation.md)生成两份清单。对清单副本分别删键、重复键、替换预期摘要、把 RUN 改作 SKIP，须报出对应差异，原件可重建。

```powershell
$suite = (Resolve-Path crates/auto-lang/test/cases/language.suite.ad).Path
cargo build --locked -p auto-lang --bin auto-case
if ($LASTEXITCODE) { throw 'auto-case 构建失败' }
& ./target/debug/auto-case.exe identity-inventory --suite $suite > "$P/identity.json"
if ($LASTEXITCODE) { throw '检查清单生成失败' }
& ./target/debug/auto-case.exe migration-inventory --schema-version 2 --suite $suite > "$P/migration.json"
if ($LASTEXITCODE) { throw '迁移清单生成失败' }
```

**V-02 · Windows 三端。** 按[固定组](../../../scripts/test-groups.toml)核对下列三个入口与子报告，直接 AC 核真实 AMD64 PE。按[1376 §6](../archive/1376-m3-windows-three-backend-acceptance.md)在独立副本将 `av.parity.1078.baseline-value` 的退出预期从 14 改成 15，真实判定须失败，恢复后为 14。把同值记录换成 ARM64 ELF 必须拒作 Windows 证据。

```powershell
$groups = @('case-av-language-parity','case-ac-language-parity','case-a2r-language-parity')
cargo t @groups --select-only
if ($LASTEXITCODE) { throw '三端选择失败' }
cargo t @groups --prepare-only --out "$P/win-prep"
if ($LASTEXITCODE) { throw '三端准备失败' }
cargo t @groups --run-prepared "$P/win-prep/prepared.json" --out "$P/win-run"
if ($LASTEXITCODE) { throw '三端复验失败' }
```

**V-03 · 标准库和资源。** 按 V-02 的准备和执行步骤另建输出，先核 `ace-av` 的 SQLite、TLS 预制件，再核 `ace-stdlib ace-stdlib-full`。按真实变更补 `ace-source ace-lowering ace-av ace-native ace-a2x ace-abi ace-foreign-contract auto-bindgen` 中受影响的完整职责组。核 1369 文件替换失败保旧、回环 HTTP 拒绝与恢复，1338、1360～1361 的移后再读拒绝、捕获和最后持有者释放，1370～1374 的挂起、异常写回与异步端口迟到不串代。保留原平台及忽略条件。正式压力另约。

**V-04 · Aunix。** 按[Linux 专组](../../specs/auto-test-case/ace-linux-suite.md)和[标准库基线](../../specs/stdlib/design/linux-validation.md)在指定制备机按[双宿主指南 §10](../../guides/m35-spark-execution.md#s4d)执行 `python -B scripts/ace_linux_inputs.py --inventory "$P/migration.json" --out "$P/inputs.json"` 和 `python -B scripts/ace_linux_inputs.py --stdlib --out "$P/stdlib.json"`，核对独立预期和整文件摘要。

先用 `python -B scripts/prepare_ace_linux.py --out "$P/base" --zig $zig --elf-linker $elfLinker` 制备基础包。另建 pilot 包，以 1078、1085 两例在同代来宾实测 14、42 后再扩批。按 `inputs.json` 中各批的 `selector` 和完整 `args` 逐批选择 `--language-modules` 或 `--language-cases`，每批使用新目录。历史 12 批中泛型三批各 40 例，不可用整个模块替换，新增语料另核差额。标准库单独传 `--stdlib-spec "$P/stdlib.json"`。Spark 制备时另传 `--spark-toolchain "$P/x1/toolchain.json"`。交付后核对包和清单摘要。

在 Aunix 按对应包执行 `python3 -B "$B/ace_linux_suite.py" --bundle "$B" --revision "$REV" --manifest-sha256 "$SHA" --out "$OUT" --stage "$STAGE"`。变量分别取包绝对路径、冻结提交、清单摘要、独立新目录与适用阶段。核 hello、repl、discover、tests、language、stdlib，核对实际 x86-64 ELF、1078 返回 14、1085 多文件返回 42，以及标准库文件和网络观察。登记目标机输出路径、回收和残留。错修订或错摘要须在消费前拒绝。

**V-05 · 交接复算。** 按两平台原始记录核对 A09、B10 和 D06，复核实际声明、尝试次数及最终可用证据。删除一个必验实测或替换一份运行库摘要后须阻止签收。控制台成本注明环境、后端与依赖，桌面 GUI 没有同版实测时保留限制。按[批量收据](../.last-batch-regression.json)向 J03 移交到期批次和未闭事项。

### 集中验收交接

按 D06 采用清单复核 1413-W 对语言生成、标准库与 ABI 的影响，核 W1/W2 的同版证据，变化或缺证时补验。T-05 保留 Aunix/x86-64 原生语言实跑，T-06 交 J03。与 J02 并行，独立于 W4 终签。

按 [分平台交接表](../../design/strategy/v06-m3-m35-execution.md#handoff) 复算适用键 **1413-W**，只引用对应阶段的原始结果，归入既有分母。

记录来源提交、工具和包、系统/架构、预期、实际、失败重放及负责人。移交时状态为待核，已有同版证据核实后可复用。原始分母、排除依据和未执行项单列。缺件、零执行、其他架构通过均不能抵扣。

## 7. 验收标准

| ID | 责任阶段 | 通过条件 |
|---|---|---|
| AC-01 | work | V-01 的候选可追溯至 D06，清单非空，所有差异能逐键解释，四种变异均检出。 |
| AC-02 | work | V-02、03 的 Windows 三端、标准库与 P0/P1 有同版证据，预期和平台反控有效。核 §6 集中验收交接项及其适用范围。 |
| AC-03 | work | V-04 有真实 Aunix 终态及错误包拒绝证据，跨包无漏项或重复计数。 |
| AC-04 | work | V-05 的两端证据与 B10 边界可重建，必验项无未解阻断，J03 与 M4～M7 有明确交接。 |
| AC-05 | review | 独立审查重算 AC-01～04，核实首败、恢复、排除和复用理由，无遗漏或未批准延后。 |
| AC-06 | merge | 落主内容与冻结身份核准，受影响并集有效，报告、路线、归档与清理记录齐全。 |

**集中验收通过条件**　上述本案适用项逐项有可复算的同版通过证据或明确范围裁定。首败需具名修复和重验。独立复审确认无漏项后方可归档或签收。

## 8. 执行步骤

- [x] T-01 work · 获授权后，核 `docs/reports/plan-1375.md` 至 `plan-1378.md`、历史提交及 §5 债务，列可复用条件与缺件。V-01，AC-01。（2026-12-22：只读核对完成，D06 冻结源差额已列，见 §9；清单生成与变异检出归 T-02）
- [x] T-02 work · 接 T-01 和 D06 采用清单，用 `auto-case` 冻结两端键与依赖，交 J02、J03 确认共同版本。V-01，AC-01。（2026-12-22：两份清单、变异负控与冻结源映射完成，见 §9；J02、J03 未开工，共同版本待其确认）
- [x] T-03 work · 接 T-02，核 `scripts/test-groups.toml` 和 Windows 三组实跑及平台反控。V-02，AC-02。同步核本案集中验收交接项。（2026-12-23：同版 `e8fbe95a9e` 重跑三组与平台反控完成；AC 636/636、A2R 670/670 整组 PASS；AV 最佳整组 752 PASS+1 ERROR，同 `source_state` 下逐键 PASS 并集 753/753（2 键由隔离 PASS 补足，单次整组 `gate_passed=true` 未取得，如实留档），1078 14→15 与 AMD64 PE/ARM64 ELF 反控有效；1413-W 同版复用核对完成，见 §9）
- [x] T-04 work · 接 T-02，核标准库、P0/P1 和 A08 既有反例与真实消费者。V-03，AC-02。（2026-12-23：全部 13 个组次/并集一次通过、0 首红，同一 `source_state=89c59038…`；`ace-av` 2625 PASS、`plan1369_` 4/4、标准库 2+23 PASS、`ace-abi` 459 PASS、A08/职责组并集全 PASS；SQLite/TLS DLL 预制件已核，具名 P0/P1 用例均实证 PASS，D-1361-01 `rt.rs` 与 931 金样相对 1375 未变，见 §9）
- [x] T-05 work · 接 T-02，按 `scripts/ace_linux_suite.py` 核制备、目标实跑与清理。V-04，AC-03。（2026-12-23：Windows 干净专树 `e8fbe95a9e` 制备 base/pilot/stdlib/12 语言批，Aunix `rig5byqh…` 原生 x86-64 实跑；公共阶段、stdlib 17/17 PASS；12 语言批最终轮 2174 行 = 2059 PASS / 0 FAIL / 115 SKIP，`lang-12` round 1 一例冷 torch 墙钟首败保留并经 round 2 通过、官方 `compare` 重放核验；26 份离线 `compare` 全过；错修订/错摘要/运行库篡改 exit 2 与 oracle 15 exit 1 反控全中，远端逐批回收清空，见 §9）
- [x] T-06 work · 接 T-03～05，复算差异，形成 §9 交接和 `docs/reports/plan-1418.md` 草稿。V-05，AC-04。（2026-12-23：V-05 拒签门三项实测 rc 0/1/1 符合预期，A09/B10/D06 与批量台账差额、J03 与 M4～M7 交接清单已形成；报告提交于专树 `efd7f85765`，见 §9）
- [x] T-07 review · 接 T-06，独立核实 V-01～05、遗漏、规避、告警、格式与三项规范字段，记录到 §9 和拟新增的 `docs/reviews/plan-1418.md`。AC-05。[✅ 2026-12-23：独立 final 复审 **final pass**，AC-01～05 满足、无阻断发现（非阻断 F-01/F-02 与 AC-06 收尾门见复审）；正式复审 [plan-1418.md](../../reviews/plan-1418.md)，复审提交 `14923c75b3`（仅文档）。]
- [x] T-08 merge · 接 T-07 通过，复核冻结提交与必要组并集，核采用落点和 J03 接收，更新路线并归档。按守卫、材料登记与路径对账要求清理。V-05，AC-06。（2026-12-23：FF 落主 `97e2fb4d0c`，merge 并集与同 `source_state` 隔离并集及 `ace-facade` 已核；CG-01～03 收口、路线与交接已写，归档与守卫清理收据见 §9 末两条）

## 9. 复审记录

### 修订前记录（以下旧排期按本节末尾的修订执行）

2026-12-20 · stage: new · PLAN-1418 r1 · outcome: pass · next: work（待执行授权）。仅完成起草。基面 `aec4456a87`，范围见 §0～8。获准后进入 T-01。尚无本案测试、独立复审或签收结果。

**2026-12-20 · 排期核对**　[顺序 5 · Windows](../../design/strategy/v06-m3-m35-execution.md#windows)。J01 接 D06、A09 与 B10，核语言、三端、标准库、历史债和回归，和 J02 并行。 对应 D06 为 OS-108，J02 为 OS-109。 本次仅更新分工，未新增实测或签收。

### 2026-12-21 · stage: new · PLAN-1418 · revision: 2 · outcome: pass（仅分工修订） · next: work（T-01）

用户确认两台主机、四种系统与架构组合。原计划 r1 文本 SHA-256 为 `7eca2aa13ae89f812291dc9a012ac5c341daa7d26bd5e539f29d1bf9a185e745`。本次仅修订计划，未新增验证通过项。此前排期和等待条件保留作历史，当前按 §§4、6～8 及 [分平台交接表](../../design/strategy/v06-m3-m35-execution.md#handoff) 执行。

接收 1413-W。保留原有验证和未决项，按本版分工完成目标环境的实测或签收核对。

采用版本、工具或场景变化时，原证据仅供对照，补验受影响项。本次修订不扩大执行、发布或环境操作授权。

**2026-12-22 · [排期同步](../../design/strategy/v06-m3-m35-execution.md)**　Windows 主办，接 OS-108 冻结版本后与 OS-109 并行，交 1419。OS-106、107 已归档，UI-261 的 Win 归档回执待责任仓同步。S5b 的五份补案不增加本案语言分母。 本次未执行，既有验收要求与进度不变。

### 2026-12-22 · stage: work · PLAN-1418 r2 · T-01 · 历史输入、提交与债务核对（Windows 主检出，只读）

**授权依据**　用户 2026-12-22 裁定「Spark 继续做新规划的五案，Win 这边继续推进，再同步后看收尾」，据此进入 T-01。T-01 只读核对，未建专树、未构建、未运行固定组；原始输出在 `D:/autostack/plan-artifacts/plan-1418/auto-lang/t01/`。

- **历史提交**　`e0b7ef36d1`（1377）、`aec4456a87`（勘查基面）是当前 `HEAD` 的祖先。`9dc0f8c675`（1375/1376 语料候选）与 `12b0d32d61`（1378 B10）不是祖先，各带 8～9 个不在 `HEAD` 的非文档提交；`git cherry` 显示其中 6 个非合并提交在 `HEAD` 均有等价补丁（Plan 1372 的 AV 写回两项、1374 Windows `export_of`、1375 Gen1 `fmod` 归类、1377 提升工作区根、1372 格式）。它们触及的 21 个文件中 15 个与 `HEAD` 逐字节相同，其余 10 个（`ac_av.rs`、`ac_cte.rs`、`ac_gen1.rs`、`ac_mn.rs`、`foreign_exec.rs`、`foreign_source.rs`、`text-runtime/src/lib.rs`、`prepare_ace_linux.py` 等）是主线其后改动。**结论：旧候选的代码内容已包含在 `HEAD`，但旧证据的版本身份不能直接沿用。**
- **D06 冻结输入**　`auto-os/docs/reports/plan-108-freeze.json`（`candidate: d06-r03`，auto-os `4bc8ea2`）钉十个源仓。逐仓对照当前 `HEAD`：

| 源仓 | 冻结提交 | 当前状态 | 代码文件差异 |
|---|---|---|---|
| auto-lang | `6766cd8286` | **不在 master 上**：该提交在 2026-12-22 变基时变空被丢弃，对象仍在但无引用 | 0（46 个仅文档） |
| auto-launcher | `1e379d9d3a` | **不在 main 上**：同日变基改写为 `447cab06df` | 0（2 个仅文档） |
| auto-explorer | `dc4605ad80` | **不在 main 上**：Explorer「在终端打开」提交停在分支（`OS108-EXPLORER-HANDOFF-MERGE`） | 10 |
| auto-os | `2170bb77e8` | 在分支上 | 2（`check_d06_candidate.py`、`apps/auto-explorer` gitlink） |
| auto-ui、auto-web、auto-down、auto-get、auto-term、auto-man | `9263a5d1fb`、`41f490cdd0`、`48cd962fbd`、`0b49579e97`、`e9f63d0e7e`、`fab61ef855` | 在分支上，与 `HEAD` 完全一致 | 0 |
| auto-os-config | `d5523a69ab` | 在分支上 | 0（2 个仅文档） |

- **债务**　§5 所列 `D-1346-01`、`D-1361-01`、`D-1371-01`、`D-1375-01`、`D-1375-02` 在 `KNOWN-DEBT-AND-RISKS.md` 中均为 OPEN，T-04 逐条核是否影响本期承诺。
- **可复用条件**　auto-ui、auto-web、auto-down、auto-get、auto-term、auto-man 六仓冻结提交与 `HEAD` 同一，同版结果可复用；auto-lang 与 auto-launcher 冻结提交的代码树与 `HEAD` 相同，可按「代码零差异 + 文档差额清单」登记等价后复用，但须在 T-02 把映射写进两端键表。
- **缺件与风险**　① auto-lang `6766cd8286` 与 auto-launcher `1e379d9d3a` 在变基后无引用，可能被 git 清理。用户 2026-12-22 确认后，两仓各建附注标签 `keep/d06-r03-source` 指向该提交，冻结记录的源身份可继续解析；两标签目前只在 Win 本机。② auto-explorer `dc4605ad80` 并入主线后 D06 须重冻，届时语言分母预计不变，按差额补验。③ 四份历史报告（1375～1378）的数值本步按 §4 表转述，未从原始收据重算，留 T-02 生成两份清单后逐键对照。

**V-01 结论**　候选可追溯到 D06 冻结记录，源身份差额已逐仓列明。清单生成与四种变异检出属 T-02，本步未执行。next: T-02。

### 2026-12-22 · stage: work · PLAN-1418 r2 · T-02 · 两份清单、冻结源映射与变异负控（Windows）

- **专树与材料**　`D:/autostack/.wt/lang-1418/auto-lang`（`plan-1418-dev`，基面 master `9f8ae2feb3`）与同组 auto-down `48cd962`；材料 `D:/autostack/plan-artifacts/plan-1418/auto-lang/t02/`（已登记为在途）。工具链 Rust/Cargo 1.98.0（`88d9e12ae`），Windows x64 MSVC。未建链接。
- **工具**　`cargo build --locked -p auto-lang --bin auto-case` exit 0，53 秒（冷编译）；`auto-case.exe` SHA-256 `34d315dd6a62a096f3dc07b26a8087a3c874100d8168ef671c455e4685604114`。构建中 `ace-core` 28 条、`ace-a2x-rust` 3 条警告为既有库警告，本案未改代码。
- **分母**　套件 `language.suite.ad` SHA-256 `93906970…c66cc`，与 [1375 §9](../archive/1375-m3-corpus-and-gen1-reconciliation.md) 记录相同。`identity-inventory`（`test-case-inventory/2`，`scope=discovery`，`executed=0`）与 `migration-inventory --schema-version 2`（`autolang.case-migration/2`）均 exit 0、各 3,104 行：**47 文件 / 821 Case / 3,104 检查**，`(suite, case, check)` 键唯一；`case_file` 均在磁盘且摘要一致。按检查行：AV RUN 753；直接 AC RUN 636 + SKIP 115；A2R RUN 670；A2PY RUN 668 + SKIP 2；合计 RUN 2,756 / SKIP 348。**与 1375 最终候选同分母**，故 1375/1376/1377 的证据分母可沿用，版本身份仍按 T-01 的等价映射登记。原件 SHA-256：identity `2ff650a8…d285e`、migration `7921e520…75279`。
- **原件可重建**　同提交重跑两条命令，两份输出与原件逐字节相同（`rebuild.txt`）；原件未被改动。
- **变异负控**（`t02_audit.py` 逐键比对，目标键 `av.parity.1078.baseline-value/ac-direct`，RUN，`expected_exit` 14）　原件自检与未改动副本均 0 错；删一键 → `MISSING_ROW` ×1；重复一键 → `DUPLICATE_ROW` ×1；替换 oracle SHA → `ORACLE_SHA256_MISMATCH` ×1；RUN 改 SKIP → `STATE_MISMATCH` + `DECLARATION_MISMATCH`（同一键）。四次均只指出该键，`rc=1`。首轮脚本对后两类多报了重复字段，修正后重跑，`audit.txt` 为准。
- **冻结源到 HEAD 的映射**（`freeze-to-head-mapping.json`）　十一仓逐一对照 `d06-r03` 冻结记录：auto-ui、auto-web、auto-down、auto-get、auto-term、auto-man 六仓冻结提交即 HEAD；auto-lang `6766cd8286` 与 auto-launcher `1e379d9d3a` 不在分支上但代码零差异（保留标签 `keep/d06-r03-source`）；auto-os 冻结 `2170bb77e8` 之后有 2 个代码文件变化（`check_d06_candidate.py`、`apps/auto-explorer` gitlink）；auto-explorer `dc4605ad80` 未并入主线，10 个代码文件差额。**语言分母不受影响**：冻结源 `6766cd8286` 到 HEAD 在 `crates/`、`scripts/`、`Cargo.lock` 上零差异；1375 旧候选到 HEAD 的用例差异只有 `aac-baseline-1044/contract-profile.tsv` 与 `m2-cert-985/ab-obligations.tsv` 两个非 language 套件文件。
- **交接**　同一分母与映射交 J02（OS-109）与 J03（1419）确认共同版本。两案均未开工，状态为**待确认**。D06 若因 Explorer 并入而重冻，按变更范围只补验受影响项。

**V-01 结论**　候选可追溯至 D06，清单非空，四种变异均检出，原件可重建。next: T-03（Windows 三端实跑与平台反控）。

### 2026-12-22 · stage: work · PLAN-1418 r2 · T-03（进行中，未通过）· Windows 三端实跑

材料 `plan-1418/auto-lang/t03/`。`cargo t case-av-language-parity case-ac-language-parity case-a2r-language-parity`：prepare exit 0（820 秒，含工具冷编译），run 门禁 **未通过**（548 秒）。三组各一次 `auto-case run --target` 调用，同一 prepared 身份。

| 目标 | 首轮 | 第二轮（`--run-prepared` 不接受单组过滤，实为三组重跑） | 隔离重放 |
|---|---|---|---|
| 直接 AC | PASS 636/636（215 秒） | FAIL 635 + 1（217 秒） | 见下 |
| A2R | PASS 670/670（128 秒） | PASS 670/670（101 秒） | 不需要 |
| AV | FAIL 745 PASS + 8 ERROR（196 秒） | FAIL 747 PASS + 6 ERROR（133 秒） | 见下 |

两组的 348 条 SKIP 是同一批带因跳过，其余为未选中的 `NOT_RUN`。

- **AV 首败（未闭）**　8 条 ERROR 全是依赖 Python/torch 的用例撞 `av.resource.execution-wall`，单条 3.4～5.1 秒，无业务断言失败。第二轮其中 `py.reflected.1137` 两例转 PASS，余 6 例仍 ERROR。隔离方式：把语料复制为独立副本，套件只留 5 个用例文件（64 Case / 239 检查），带 prepare 记录的环境变量（`ACE_AV_PROVIDER_ROOT`、`AC_AV_CASE_WORKER`、`AUTO_FIXED_CASE_PARENT`），同一 prepared 工具跑 5 次。**7 例在 5 次中至少 4 次通过**（每次 2.0～2.7 秒；`py.slicing.1127.numpy-torch` 4/5）。**`py.float-args.1129.torch-lr-computed` 5 次全败**，消息为 `console preparation exceeded wall budget`，每次恰 3,000 毫秒，即 `limits.wall` 在控制台输出阶段被撞破。加两轮整组共 7/7 失败，**不能按负载抖动归因**。
- **归因线索**　`crates/av-core/src/av.rs` 在 1376 候选 `9dc0f8c675` 与当前 `HEAD` 逐字节相同，即 AV 核心与 1376 当时通过的是同一份代码；本机同类用例耗时 2.0～2.7 秒，距 3 秒预算余量很窄。运行时 CPU 约 49%，有其他会话与常驻进程。相关开放债务：`D-1139-AV-WALL-PER-STEP-HEAP`、`D-1351-02`。**尚无证据区分「本机变慢」与「预算余量本身不足」，T-03 的 AV 不得计通过。**
- **直接 AC 的单次失败**　`av.parity.1080.named-ctor-reordered / ac-direct` 第二轮原生 exe 运行阶段 11.3 秒撞截止（`mn.infra: … Deadline`），首轮通过。独立副本隔离 3 次全 PASS，每次 1.2～1.7 秒。按环境归因记录，首次红保留。
- **无效尝试（不计证据）**　① `auto-case run --case/--check --target` 不起过滤作用（运行器带 `--target` 时不看这两个参数），首轮「隔离」实际每次跑了整个目标组；② 不带 provider 环境的独立副本里 torch 用例 0 毫秒即报 `ACE_AV_PROVIDER_ROOT is not set`；③ 首次生成的套件副本因正则截断不合法，已重生成并用 `identity-inventory` 校验。
- **未做**　V-02 的两项平台反控（1078 退出预期 14 改 15 须判失败、ARM64 ELF 记录须被拒作 Windows 证据）与直接 AC 的真实 AMD64 PE 核对。

**V-02 现状**　直接 AC 与 A2R 有同版通过证据；AV 有 1 条未闭首败。next: 空闲时段重放 AV 整组并测 torch 外部调用耗时，仍红则交 AV 负责人；随后做平台反控。

### 2026-12-23 · stage: work · PLAN-1418 r2 · T-03 续作 · 同版三组、隔离重放与平台反控（Windows）

- **恢复与专树对齐**　`plan-1418-dev` 无自有提交，已从 `9f8ae2feb3` 快进到当时 master `e8fbe95a9e78b7f9b661f975b921f305cfa050dc`；工作树干净、无链接。相对 D06 `d06-r03` 冻结 `auto-lang=6766cd8286`（保留标签 `keep/d06-r03-source` 解析提交仍为 `6766cd8286`），到 `e8fbe95a9e` 共 14 个非测试代码文件差异（`crates/av/src/cache.rs` 与 `live_session/{cache,lazy}.rs` 小组件缓存预算/GC、`auto-lang-ace-host/src/project_script.rs` 脚本宿主步/槽预算、`auto-ape`/`crates/artifacts` 相关及其测试；`language.suite` 语料、`Cargo.lock`、`scripts/` 零差异）。三组实测均在 `e8fbe95a9e`（D06 冻结源之上叠加这 14 个文件）完成，同一 `source_state=89c59038b9646d2b5d79a7a0ac1f4767ebe65fd58bece0bfcbb8287e5a182cd0`。D06 是否需把这 14 个文件纳入重冻交 D06 责任方与 J03 裁定，本案不擅自改 D06 采用清单。
- **V-01 同版复算与更正**　`auto-case`（重新构建 exit 0 / 7.17 s）`identity-inventory` 与 `migration-inventory` exit 0：3104 键与 T-02 集合完全一致，`semantic` 3104 行零差异；文件 SHA 差异仅来自 `--suite` 路径分隔符写法（`origin.case_file` / `origin.suite_path` 字段）。在 `t02b-e8fbe95a9e/identity.json` 上重跑 `t02_mutate.py`+`t02_audit.py`：control 0 错，删键 `MISSING_ROW`×1、重键 `DUPLICATE_ROW`×1、换 oracle 摘要 `ORACLE_SHA256_MISMATCH`×1、RUN→SKIP `STATE_MISMATCH`+`DECLARATION_MISMATCH`（4 次均 rc=1 且只指 `av.parity.1078.baseline-value/ac-direct`）。**更正 12-22 记录①**：实测 `auto-case run --suite S --case C --check av --target av` 过滤有效（3104 行中 1 行执行，其余 NOT_RUN/SKIP 仅列出），先前系误读报告 NOT_RUN 行；真正忽略位置组过滤的是 `cargo t ... --run-prepared`（`fixed-tests.py` 用 `plan_from_manifest` 覆盖选择）。
- **V-02 三组同版实跑**（`t03b/`，`source_state=89c59038…`）：`--select-only` rc 0；`--prepare-only` rc 0 / 152.0 s（`prepared_seconds=151.515`）；`--run-prepared` 总墙钟 324.5 s、driver rc 1、`gate_passed=false`、三 invocation 的 `prepared_source_state == source_state`。直接 AC **636/636 PASS**（118.6 s）、A2R **670/670 PASS**（93.8 s）；AV **751 PASS + 2 ERROR**（108.3 s）。三组各 348 行 SKIP（同一批声明跳过）、其余 `NOT_RUN`；逐键对账 expected RUN（AV 753 / AC 636 / A2R 670）与实际执行集合相等，missing=0、extra=0、身份摘要错配=0、`load_errors=[]`、`coverage_gaps=[]`。AC 的 636 行全部为 `ac-direct` 行（含真实 AMD64 PE，见下）。
- **AV 单组整组复跑与首败保留**（`t03b-av-only/`）：单组 `--prepare-only` 各约 6 s。第 1 轮 **752 PASS + 1 ERROR**（117.5 s，仅 `torch-lr-computed` 3471 ms `execution-wall`，`numpy-torch` 本轮整组 PASS）；第 2 轮遇外部负载尖峰 **747 PASS + 6 ERROR**（127.8 s，6 例 torch 均在 3.2～3.5 s 撞 `execution-wall`，无断言失败）。AV **单次整组 `gate_passed=true` 未取得**。
- **隔离重放（`t03b-post/`，同 `source_state`、同 prepared `case-parent`/`av-worker`/provider 环境，原完整套件加 `--case/--check/--target`）**　三组主轮所有非 PASS 选中行（仅上述 2 例 AV）隔离重放：`py.slicing.1127.numpy-torch` 第 1 次即 PASS（duration 2659 ms，命令墙钟 10.71 s）；`py.float-args.1129.torch-lr-computed` 第 1 次 ERROR（duration 3242 ms，`console preparation exceeded wall budget`）→ 第 2 次 **PASS**（duration 2639 ms，命令墙钟 10.61 s），两次原始报告均保留。两者均属 OPEN 债 `D-1129-04`（AV 墙钟含第三方 torch 导入，owner=AV 执行预算）。**同一 `source_state` 下逐键 PASS 并集**：AV **753/753**（其中 `numpy-torch` 在 AV 单组第 1 轮整组也 PASS，`torch-lr-computed` 由隔离 PASS 补足）、AC **636/636**、A2R **670/670**，无 missing（`t03b/pass-union-summary.json`）。按 1376 T-03 先例区分「逐键同版通过并集」与「整组单次全绿」，不把并集写成 `gate_passed=true`；T-07 复审核此口径。
- **V-02 平台反控（`t03b-post/`）**　① 1078 oracle 14→15：复制整棵 16 MB `test/cases` 副本，仅把 `expressions.case.ad` 中 `### Probe ac-direct` 的 `exit: 14` 改为 `15`（AV 的 `exit: 14` 不动）：原件 AC 单例 PASS（native exit 14），变异副本真实判定 **FAIL**（rc=1，`exit[exit] mismatch: expected "15", actual "Some(14)"`，native exit 仍 14），恢复后 PASS；仓内原件 SHA-256 前后均为 `b3c3cf6f…5d42`。② AMD64 PE 与 ARM64 拒绝：取正控 1078 实产 `mn8-out-*.exe`（2,560 B，SHA `a8a51964…0659`），读得 `MZ`、`PE\0\0`、COFF machine `0x8664`、Optional magic `0x20b`，receipt exit 14；平台记录校验器对原记录判 `valid=true`（rc 0），把记录 8 个平台字段改为 Linux/AArch64/ELF64（保持 exit 14 不变）判 `valid=false` 且**恰好 8 项 `PLATFORM_MISMATCH`**（rc 1），仅把记录的二进制文件路径换成 ARM64 ELF64（`e_machine=183`）字节也判 `valid=false`（rc 1），恢复原件判 `valid=true`。运行宿主 `sys.platform=win32`、`platform.machine()=AMD64`、工具 `timing_environment.platform=win32`。
- **占用与 1413-W 交接核对**　运行前占用预检等到 `cargo.exe/rustc.exe` 归零才启动；准备前其它会话占用（`ape-wave7c` 的 `auto-parser-cli` 等）已记录，期间未杀他人进程、未跑 Linux/WSL 腿。**1413-W**：分平台交接表标为 Windows 已闭环（W1 1399、W2 1400 已归档消费，`1043/1043`）；实测提交 `25b79285a9` 与 W1 复核提交 `3d0aafb620` 到 `e8fbe95a9e` 在 `crates/a2r-std`、`auto-generation-core`、`auto-host-runtime`、`a2x-{rust,core,ts,worker,python}` 及 `Cargo.lock` 上 `git diff` 为空，同版证据可复用；本案 T-04 另在当前提交补跑 `ace-a2x` 与 `ace-abi` 完整组。

next: T-04（V-03 标准库、P0/P1 与受影响职责组）。

### 2026-12-23 · stage: work · PLAN-1418 r2 · T-04 · V-03 标准库、P0/P1 与职责组并集（Windows）

- **范围与身份**　提交 `e8fbe95a9e`、工作树全程干净（前后 `git status --porcelain` 均空），全部阶段同一 `source_state=89c59038b9646d2b5d79a7a0ac1f4767ebe65fd58bece0bfcbb8287e5a182cd0`（与 T-03 三组完全相同），每次运行 `source_state == prepared_source_state` 且 `gate_passed=true`、parent rc=0、child errors=0。材料 `plan-1418/auto-lang/t04/`（汇总 `t04-final-summary.json`）。Windows 本机实跑，未跑 Linux/WSL 腿，保留原 ignored/排除条件。
- **SQLite/TLS 预制件与标准库**　先 `ace-av --prepare-only`（481.14 s，rc 0）预建 provider，核得 `target/debug/ace_std_sqlite.dll` 与 `ace_tls_stream_provider.dll` 均已生成并记录摘要；随后 `ace-stdlib ace-stdlib-full` 独立 `--prepare-only`（226.85 s）与 `--run-prepared`（35.47 s）：`ace-stdlib` **2/2 PASS**、`ace-stdlib-full` **23/23 PASS**（含 SQLite/TLS 真实 provider 加载用例，未发生 1376 当时的 `missing built provider dll` 首红）。
- **完整职责组结果**（executed = PASS，`excluded` 为原条件排除/ignored）：

| 阶段 | 准备 s | 运行墙钟 s（invocation s） | 结果 |
|---|---|---|---|
| `ace-av` 全组 | 481.14 | 317.90（317.85） | 2625 PASS，excluded 1，errors 0，`gate_passed=true` |
| `ace-av --test-name plan1369_`（复用 `av` prepared） | —（复用） | 22.84（22.83） | 4/4 PASS，`gate_passed=true` |
| `ace-stdlib` + `ace-stdlib-full` | 226.85 | 35.47（3.22 + 32.24） | 2 PASS + 23 PASS，errors 0 |
| `ace-abi` | 101.06 | 105.08（105.07） | 459 PASS，excluded 0，errors 0 |
| 并集：`ace-native`/`ace-a2x`/`ace-lowering`/`ace-source`/`ace-adapters`/`ace-foreign-contract`/`auto-bindgen` | 386.60 | 202.42（78.11 / 93.09 / 1.33 / 17.16 / 10.43 / 1.13 / 1.04） | 545(ex 2) / 718(ex 15) / 12 / 1449(ex 1) / 130(ex 6) / 73 / 48 全 PASS，errors 0 |

  discovery 与 cleanup 未从 invocation 墙钟中单独拆分（同阶段内逐 invocation 顺序执行，不并发）。本计划未新增任何测试用例（**no new cases**；libtest `exec_time` 为原有用例原始样本耗时，其原预算/忽略条件未改）。
- **V-03 点名行为逐项核对**（在以上 `results.json` 的 libtest `event="ok"` 行中实证命中，全名清单在 `t04-final-summary.json`）：
  - 1369 文件替换/回环 HTTP：`plan1369_` 专测 4/4 PASS（`plan1369_v01_v02_file_path_nul_replace_and_reopen_cross_end`、HTTP framing/errors/recovery、文件与 HTTP 两个 unauthorized 拒绝与恢复测试）；另在 Aunix `/4` 标准库中亦独立跑替换失败保旧与回环 HTTP（见 T-05）。
  - 1338 安全：`plan1338_memory_safety` 模块 AV 13 个测试全部 `ok`（另 `ace-native` 全组 545 PASS 含 native 1338 模块）。
  - 1360～1361 移后再读拒绝、捕获与释放：`plan1360_*` 3 项、`move_then_read` 拒绝 2 项、`use_after_move` 6 项、`plan1361_owned_async_capture` 5 项（含 v04 use-after-move/负控与 v05 多轮生命周期/ledger 负控）均 `ok`；最后持有者释放 `last_owner` 相关 5 项 `ok`（含 `shared_handle_releases_once_at_last_owner`、`releases_last_owner`）。931 Rust 用例 `p931_*` **13/13 `ok`**（在 `ace-a2x` 组内）。
  - 1370～1374 挂起、异常写回、异步端口迟到不串代：`plan1370_*` 4 项（取消恢复、泛型异步值变化、限额、借用先消费再 wait）`ok`；生成器挂起/关闭与终持断言 `m2_v03_generator_lazy_suspend_finally_and_idempotent_close`、`m3_generator_*`（交错实例保留调用方载荷至终释放等）`ok`；1372 异常写回 `owned_mut_writeback_commits_before_the_remaining_frame_sweep`、`owned_mut_writeback_commit_fault_finishes_unwound_frame_cleanup` `ok`；1373 时钟/provider 替换 `avrs_stdlib_1114` 模块 12 项与 `stdlib_autodown_ffi_1293_exec` `ok`；1374 异步 FFI 终态 `ffi_3b_slice_async_parity_1310` 模块 6 项全 `ok`（含 `v06_p0_async_safety_hardening_1311` 所在模块）。1374 迟到 A/B 999 vs 44 次序与 generation 语义由该模块原断言保证。
- **点名债务 §5.3 复核（`debt-facts.json`）**　五项均仍 OPEN 于债务表，均非本期三端/标准库/P0P1 必验阻断（沿用 1376 收口口径）：① `D-1346-01` 类型嵌套深度（12k 层栈溢出类探针）超公共语料规模，语料无此输入，留语言 owner；② `D-1361-01` 931 `record-text` 金样 `a2x_runtime.rs` 快照漂移：`crates/a2x-rust/src/rt.rs` git blob 在 1375 候选 `9dc0f8c675` 与当前 HEAD 同为 `8baf51de…`、`a2r-owned-temporaries-931/` 金样目录零 diff，而 931 逻辑 Rust 套件 13 项与语言 A2R 670 行全 PASS，证明非本期承诺回归；③ `D-1371-01` `av.parity.1089.close-finally-once/ac-direct` 在 T-03 `identity.json` 仍为原具名 SKIP（`source.nested-fn-no-capture` / `skip_owner=PLAN-1068`），未改声明、未充 PASS；④ `D-1375-01` `legacy-map.tsv` SHA 仍为 `3a0c303b…`（未变），30 个非公共目标 Case 前缀在 `language.suite` 中出现数为 **0**，不计公共 PASS；⑤ `D-1375-02` Gen1 `fmod` 的 `gen1.link.fmod` `named_gap` 分类仍在 `ac_gen1.rs`（行 732），`gen1` RUN 28 行属 Gen1 车道，按 §5.2 不计入 J01 三端分母（三端只取 `av`/`ac-direct`/`a2r`）。
- **新增差异/反控补充**　D06 `6766cd8286` 到实测 `e8fbe95a9e` 的 14 个非测试代码文件差额已在 T-03 §9 条目列出；其中 `crates/av` 缓存与 `project_script.rs` 消费者组 `ace-av` 在本轮 2625 PASS，D06 正式采用源是否更新由 D06/J03 决定（列入 J03 交接待确认项）。

next: T-05（V-04 Aunix 制备、目标实跑、负控与回收）。

### 2026-12-23 · stage: work · PLAN-1418 r2 · T-05 · V-04 Aunix 原生实跑、负控、离线核对与回收

- **制备源与工具**：专树 `plan-1418-dev` 干净冻结提交 `e8fbe95a9e78b7f9b661f975b921f305cfa050dc`（每包制备前 `git status --porcelain` 均为空，未用 `--allow-dirty`），`Cargo.lock` git blob `96c76e81644cb2f5…`。`inputs.json` 由该树 `migration.json` 经 `scripts/ace_linux_inputs.py` 生成（`file_sha256=264365b292d33ea0b05fe1c6add660fcc6d00f450501ba53f2efd1e91b47417c`，`input_sha256=add355ab74da173b454f2f30c7de6237086aa55ae2502e096bad8e0b181e5d4c`）：12 批 2,174 声明行、115 具名跳过；`stdlib.json` 文件 SHA `e66358ac70f935c669dcf12abb9b85f4df9662b24054dad55628cd49b28d6d85`（与 `linux-validation.md` 冻结摘要一致，5 Case / 17 格）。Windows 宿主 `prepare_ace_linux.py --zig D:/soft/zig/zig.exe`（0.15.1）`--elf-linker` 为 Aunix 核过的 GNU ld 2.46（SHA `aec89023ac8e374bdbc4127c6d531c72c0d2988d186aa40acd2eb95287c6fb60`）。未传 `--spark-toolchain`（Windows 制备方）。
- **目标身份**：开发来宾 `AutoOS-COSMIC`（重启后 DHCP 恢复为 `192.168.29.131`，`visus` 默认密钥登录），`uname -sm` = `Linux x86_64`，代际 `GENERATION=/nix/store/rig5byqhf47sgywip89qxqxb13adjyc5-nixos-system-nixos-26.05.19800101.dirty`，`glibc 2.42`，`umask 0022`。解释器全程用绝对路径 `/nix/store/sz12db08vzcrgll5va9gh6v9kgzgp97w-python3-3.14.7-env/bin/python3`（非交互 PATH 无 `python3`；Python 3.14.7、numpy 2.4.4、torch 2.11.0、SOABI `cpython-314-x86_64-linux-gnu` 已实测 import；`ace_linux_suite.py` 自行设置 `LD_PRELOAD`/`PYTHONHOME`）。
- **消费前与执行纪律**：每包 tar 流上传至远端 `/home/visus/plan-artifacts/plan-1418/auto-lang/bundles/<batch>`（保执行位），先用独立远端 Python 脚本核 `manifest.json` SHA、`ace_linux_suite.py` SHA 及 `manifest['files']` 全部文件 SHA 后才运行包内脚本；`--out` 按套件强制取包父目录下同级全新路径（中途发现放独立 `runs/` 目录会被套件 `PREPARATION_REQUIRED: output must be a fresh path in the bundle parent scope` 正确拒绝，属未产生目标收据的准备前失败，已记录并纠正，不计产品测试失败）。每阶段拉回结果并核远端/本地 `result.json` SHA 一致后清理远端输出目录。所有有效语言/stdlib 轮次 `work_leftovers` 均为 `[]`。
- **公共阶段与标准库**：base `/2`（manifest `bd1d8accc22619e0469b348a14022da26e57390079be4004dea9c0db5e489c1b`，prep 303.795 s，17 条命令 exit 全 0）hello/repl/discover/tests 全 PASS；pilot `/3`（manifest `5bc129d7fcef68ce6671993377105fbfb95c83dbebbdb1cd3a6490c0c75b8724`，prep 149.582 s）公共四阶段与 `language` 全 PASS，1078 三端 14、1085 三端 42（6 行 PASS），通过后才扩批；`lang-01` 公共四阶段亦全 PASS。stdlib `/4`（manifest `3f58beb421d56d33dbed0417514143a387977d3289b1f71bd7299407428c8f57`，prep 586.627 s）`--stage stdlib` exit 0，**17/17 PASS / 0 FAIL**，leftovers `[]`（含文件替换失败保旧与恢复、回环 HTTP 对端观察）。
- **12 语言批 Aunix 实跑**（每批独立 `--out` 本地目录、按 `inputs.json` 各批 `selector`+完整 `args`；泛型三批各 40 Case 按 `--language-cases` 拆分）：

| 批次 | manifest SHA-256（前缀 12） | prep s | 最终轮 total / PASS / FAIL / SKIP | exit | `compare` |
|---|---|---|---|---|---|
| `lang-01` | `38e1ff435224` | 219.479 | 228 / 227 / 0 / 1 | 0 | PASS |
| `lang-02` | `e55d4072424b` | 245.365 | 207 / 207 / 0 / 0 | 0 | PASS |
| `lang-03` | `cc95c54abac4` | 234.598 | 189 / 189 / 0 / 0 | 0 | PASS |
| `lang-04` | `829dfa372232` | 273.617 | 204 / 204 / 0 / 0 | 0 | PASS |
| `lang-05` | `281cdd4e550b` | 203.656 | 171 / 167 / 0 / 4 | 0 | PASS |
| `lang-06` | `cae17a8886e2` | 349.966 | 251 / 237 / 0 / 14 | 0 | PASS |
| `lang-07` | `97a0d2966c8a` | 265.234 | 178 / 176 / 0 / 2 | 0 | PASS |
| `lang-08` | `65acd658bdce` | 250.203 | 120 / 119 / 0 / 1 | 0 | PASS |
| `lang-09` | `561719f43674` | 97.985 | 195 / 172 / 0 / 23 | 0 | PASS |
| `lang-10` | `acc4910b5b57` | 123.673 | 120 / 120 / 0 / 0 | 0 | PASS |
| `lang-11` | `6506a3d71db2` | 142.111 | 120 / 119 / 0 / 1 | 0 | PASS |
| `lang-12` | `529067883f52` | 207.852 | **最终轮（round 2）** 191 / 122 / 0 / 69（round 1 为 191 / 121 / 1 / 69） | round 1=1 → round 2=0 | 两轮链 PASS |

  - **`lang-12` 首败与重放（保留）**：round 1（rc=1，`passed=false`）191 行 = 121 PASS / **1 FAIL** / 69 SKIP，唯一失败 `py.float-args.1129.torch-lr-computed` / `av`：`outcome mismatch: expected success, actual 'resource'`（`av.resource.execution-wall: console preparation exceeded wall budget`），`result.json` SHA `76493bf129e2c2950f3c07b0375c1655808e64eb3c04f310c6b7b0057593aa7b`；round 2 同输入同包重跑 rc=0、122 PASS / 0 FAIL / 69 SKIP（`result.json` SHA `4d5ae970873e4ee4998b6523a1264e5b92df95fd322f5eba2161dff89238f6e8`，带 `previous_result_sha256` 与 `reason`），官方 `compare` `verify_replay` 核过重放链通过。其余 11 批全一轮通过。
  - **总量守恒**：12 批最终轮共 2,174 行 / **2,174 唯一键**，与 `inputs.json` 键集合完全相等（missing=0、extra=0、无重复；顶层列表拼接顺序不同不影响逐键集合与逐批 `compare` 的 `result keys` 核对）。按后端：AV **753 PASS**（115 AC SKIP 之外 AV 0 SKIP），直接 AC **636 PASS + 115 SKIP**，A2R **670 PASS**；合计 **2059 PASS / 0 FAIL / 115 SKIP**。SKIP 键集与声明 SKIP 完全一致，skip 载荷与原声明不一致数 0。逐批行数与 1377 r5 T-15 完全一致（1377 的原失败在本版同输入或 Python 3.14 环境下未再出现业务 FAIL）。
- **离线核对**：`compare_ace_linux_results.py --language <inputs.json> --stdlib <stdlib.json> --single W/<batch>/<stage>`（附独立重算的 `index/language/stdlib` 文件 SHA）共 **26 份**（base 4 + pilot 5 + stdlib 1 + lang-01 5 + 其余 11 批 language 各 1），**26/26 rc=0 且 `passed=true`**，`replays` 记录了 `lang-12` 那条合法重放。因本案只有 Windows 单一制备方（W），未跑 Spark S 制方对照，故未用要求 W+S 的 `full` 模式，也不宣称 W/S 双制方交叉等价签收（J03 知悉此边界）。
- **四项目标负控（全部有效）**：① 真实字节拷贝（`st_nlink=1`，因套件第 385 行明确拒绝硬链接 `nlink!=1`）篡改 `mn-linux-av-runner` → **exit 2**（`PREPARATION_REQUIRED: missing or changed mn-linux-av-runner`，未创建 `--out`），原 `base` manifest 哈希不变；② 错 `--revision`（40×0）→ **exit 2**（`revision/ABI/profile mismatch`，未创建 `--out`）；③ 错 `--manifest-sha256`（64×0）→ **exit 2**（`missing or changed Linux bundle manifest`，未创建 `--out`）；④ 真实字节拷贝内仅将 `language-plan.json` 中 1078 `ac-direct` 的 `expect.exit` 14→15 并重写该 plan 摘要与 manifest 后跑 `--stage language --case av.parity.1078.baseline-value` → **exit 1**、真实判定 **2 PASS / 1 FAIL**（`exit mismatch: expected 15, actual 14`），`result.json` 远端/本地 SHA 一致，原 `pilot` manifest 哈希不变。
- **回收与残留**：远端每批结果拉回核哈希后即删远端结果目录、每批核对通过后删远端 bundle，负控副本亦全部删除；终态检查远端 `bundles/` 与 `runs/` 均为空目录（无任何文件或子目录残留，无 `work` 目录），Aunix 根盘可用回到 8.0 GB。远端根 `/home/visus/plan-artifacts/plan-1418/auto-lang` 保留两个空目录待 merge 收尾整体删除。本地 D 盘曾因其它会话构建一度降至 5.4 GB 可用，本案仅删除本专树 `target/debug/incremental`（23.71 GB 纯增量缓存，不影响任何已生成二进制/结果）及已核验批次的本地冗余 ELF 包目录（manifest/plan/结果已在 `t05/index/W/` 硬链接保全），可用回升至约 25 GB。B10/语言工具/成本/债务复算与拒签门见 T-06。

### 2026-12-23 · stage: work · PLAN-1418 r2 · T-06 与 work 交付交接（execution_done）

- **V-05 复算与拒签门**　A09（1375/1376）与 B10（1378）对照、D06 `6766cd8286` → `e8fbe95a9e` 差额（14 个非测试代码文件，语料/锁/脚本零 diff）已在 `docs/reports/plan-1418.md` §2、§6 列明；B10 桌面 GUI AC 保持未测限制与 1378 阻断原因（`ace.desktop: ac guest requires Windows`、`.acmod.dll` PE/`LoadLibraryExW`），控制台成本附本版 `hello` `wall_seconds` 及环境/后端/依赖口径，不与 1378 历史热样混作同口径。**V-05 拒签门实测**（`v05_gate.py`，独立应有键清单 4,135 条：Windows 三端 RUN 2,059 + Aunix 语言 RUN 2,059 + stdlib 17；运行库摘要 3 项取自 `prepared.json` 回执/`elf-linker` 冻结摘要并与实文件重算一致）：完整包 rc=0 `valid=true`；仅从实测 `observed` 删除 1 条必验收据（应有清单不变）→ rc=1 `MISSING_REQUIRED_EVIDENCE`；仅替换 1 项运行库实测摘要 → rc=1 `RUNTIME_DIGEST_MISMATCH`（结果在 `t05/v05-gate-results.json`）。
- **批量收据移交 J03**　`.last-batch-regression.json` 上次覆盖 `3d0aafb620`（PLAN-1400，`cargo t all` 35 invocation / 36 组，executed 1,674 PASS、excluded 14、`gate_passed=true`）；到实测提交 `e8fbe95a9e` 有 **58** 个提交、到写稿时 master `f9c9c0b339` 有 **61** 个提交。本案编号 1418 非 10 倍数、不自行触发/改台账，按 V-05 移交 J03 在其 V-04 核对并执行单实例批量（见报告 §6.3/§7.1）。
- **交付物与身份**　work 实施树/分支：`D:/autostack/.wt/lang-1418/auto-lang` / `plan-1418-dev`；被测代码基面 `e8fbe95a9e78b7f9b661f975b921f305cfa050dc`，`source_state=89c59038b9646d2b5d79a7a0ac1f4767ebe65fd58bece0bfcbb8287e5a182cd0`；依赖 auto-down 兄弟 `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`；`work` 报告提交 **`efd7f857650f0276f248dafe572b8552cd0126e7`**（仅新增 `docs/reports/plan-1418.md`，零代码改动；报告 blob 在库内为 LF）。依赖冻结映射与 J03 待确认版本问题已在报告 §2/§7.1 写清。
- **任务与验收映射**　T-01～T-06 已完成并勾选（`current_step=6`）：T-01/T-02 → V-01/AC-01；T-03 → V-02/AC-02（三端逐键同版 PASS 并集 753/636/670 + 平台/oracle 反控 + 1413-W 同版复用核对）；T-04 → V-03/AC-02（标准库/P0P1/职责组全绿与债务复核）；T-05 → V-04/AC-03（Aunix 真实原生终态与错误包拒绝、跨批无漏无重）；T-06 → V-05/AC-04 工作侧证据（两端差异可重建、J03 与 M4～M7 交接包已成文）。AC-05 归 T-07 review，AC-06 归 T-08 merge。
- **交复审明确保留的判断点与未闭门（不掩盖）**：① Windows AV **单次整组 `gate_passed=true` 未取得**（主轮 751P+2E、AV 单组轮 1 752P+1E、轮 2 747P+6E），依据同一 `source_state` 下 AV 753/753 逐键 PASS 并集（2 键隔离 PASS 补足）与 1376 T-03 先例提请复审裁定 AC-02；② Aunix 12 批最终轮 2059/0/115，但 `lang-12` round 1 有 1 条冷 torch 首败（已保留并由官方 `compare` 重放链核验），两平台 AV 墙钟同属 OPEN 债 `D-1129-04`；③ D06 冻结 `6766cd8286` 与实测 `e8fbe95a9e` 有 14 个代码文件差额，D06 是否重冻及 J02/J03 对共同版本的确认**外部待回执**（J03 1419 仍 `drafting`、J02 OS-109 进行中）；④ 无规范增量，三项字段保持空；未跑 Linux/WSL（Windows 侧按裁定排除）、A2PY、Gen1、ARM64、正式压力套件与 `cargo t all`。next: T-07 独立复审（AC-05）。

### 2026-12-23 · stage: review · review_scope: final · PLAN-1418 r2 · reviewer_identity: 独立复审子代理（Kimi Code 独立上下文，非实现会话；对代码/证据只读，未改产品代码/预算/oracle） · reviewed_commit: `efd7f857650f0276f248dafe572b8552cd0126e7` · outcome: final pass

- **正式 Review 与提交**：Review 文档 [plan-1418.md](../../reviews/plan-1418.md)（注意：本文件归档移入 `docs/plans/archive/` 时须将该链接改为 `../../reviews/plan-1418.md`）；复审 documentation-only 提交 `review_record_commit` = **`14923c75b37375a391a3d68ac06720a0388b1070`**（仅新增 `docs/reviews/plan-1418.md`，相对 `e8fbe95a9e` 代码零改动），Review 文件内容 SHA-256 `46bed3f826554f5a21220e40c545ce3e4cb4c1fc1941d1138e5125b640897663`。`reviewed_commit` 固定为 `efd7f857…`；实施树 `D:/autostack/.wt/lang-1418/auto-lang` / 分支 `plan-1418-dev`（写复审前干净）。
- **基线/依赖与合同哈希**：分支原基面 `9f8ae2feb3`；被测代码提交 `e8fbe95a9e78b7f9b661f975b921f305cfa050dc`、`source_state=89c59038b9646d2b5d79a7a0ac1f4767ebe65fd58bece0bfcbb8287e5a182cd0`；依赖 auto-down detached `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`；D06 标签 `keep/d06-r03-source^{commit}`=`6766cd828653ed920bc33fd2aae0014c4f8eb9d8`。§§0～8 切片（`## 0. 变更摘要` 起至 `## 9. 复审记录` 前，UTF-8）SHA-256：**复审冻结基线（T-07 勾选前）= `cd6266fcee7ffce294682abca87afafef981dffd2866ac2fe508bfe287f8493b`**（即 Review 文首 approved semantic baseline）；T-07 `[x]` 簿记后切片 SHA-256 = `7d9bc1362bd62c8905034615a9d95bacef378ff4383d13bdff6718f7b3347113`。经 `difflib` 逐行核验，两次切片差异**仅为 T-07 一行由 `[ ]` 改为 `[x]` 并追加完成注记**，§§0～7 与 §8 其它任务/合同文字零改动（Review 文首「不改动 §§0～8 文本」指语义合同条款未改，特在此精确说明原始切片哈希因 §8 内 T-07 勾选而变化）。三项规范字段保持 `[]`。
- **独立自跑与证据复用**：复审方未重跑三组/V-03 并集/Aunix 12 批（全机有他会话 cargo/rustc，且原件充分），直接从原始 `report.json`/`result.json`/receipts 重算；自跑只读复算 `review/audit_all.py`（rc 0，2.47 s）、`v05_gate.py` 三包（rc **0/1/1**）、`platform_record.py` 三例（rc **0/1/1**，errors 0/8/3）、官方 `compare --single` 两份全新 `--out`（`W/lang-12/language` 含重放链与 `W/stdlib/stdlib`，均 rc=0/`passed=true`）、5 份 `t02_audit.py` 重跑（rc 0/1/1/1/1 且 `by_kind` 全中），以及 Aunix 只读 SSH（`Linux x86_64`、同代 `rig5byqh…`、`bundles/` 与 `runs/` 实测空目录）与 git 差额/`diff --check`（rc 0）。no new cases；无隐式 build（`--run-prepared` 走 archive/prepared entry），debug/test profile；无新增警告、无调试 print、无 `specs.json` 写入；无 SD（路线/总表更新留 T-08）。
- **AC 结论与三个判断点**：**AC-01 PASS**（47/821/3104、RUN 2756/SKIP 348、semantic 与 1375 零差异、四变异均检出、D06 可追溯）。**AC-02 PASS**：Windows AC 636/636、A2R 670/670 整组 PASS，AV 单次整组 `gate_passed=true` 未取得（最佳 752P+1E），但同一 `source_state` 下 753/753 键均有真实 PASS（主轮 2 非 PASS 由隔离 PASS 补足，与 AV-only a1 合并同样 753）；**复审明确范围裁定**：AC-02 原文要求「有同版证据」而非字面 `gate_passed=true`（区别于 1421 AC-04 字面门槛及其所需用户裁定），按 1376 先例与 §6「逐项有可复算的同版通过证据」，逐键同版并集满足 AC-02，原组 FAIL 与 OPEN 债 `D-1129-04` 不冒称转绿；平台/oracle 反控有效，V-03 全 PASS、named P0/P1 全命中，1413-W 复用合规且未重复计分母。**AC-03 PASS**：Aunix 12 批最终轮 2174 唯一键 missing/extra=0（AV753/AC636+115S/A2R670）、stdlib 17/17、26 份 `compare` 全过；`lang-12` round 1 冷 torch 墙钟首败属 `D-1129-04` 预算债（具名归因/owner），round 2 同 `input_sha256`/manifest/代际重放由官方 `verify_replay` 与前驱哈希链核验通过，满足「首败需具名修复和重验」对预算环境型首败的适用方式；四负控全中。**AC-04 PASS（工作阶段）**：两端证据/B10 边界/成本口径可重建，V-05 拒签门 `required_keys` 4,135 独立于 `observed` 且与声明集合相等，J03 与 M4～M7 交接包完整并如实标为待接收方确认；**J03 实际接收回执与 D06 采用落点列为 T-08 具名 closeout gates**。**AC-05 PASS**；AC-06 留 T-08。`D-1346-01`/`D-1361-01`/`D-1371-01`/`D-1375-01`/`D-1375-02` 五项 OPEN 债独立复核均非本期阻断。
- **Findings / 遗留边界与外部状态更新**：非阻断 F-01（low，表述精确度：`6766cd8286..e8fbe95a9e` 为 14 个 `.rs`=10 非测试源码+4 测试文件、另 50 个 docs 共 64 路径；重放链 `previous_result_sha256`/`reason` 在 index receipt 而非 `result.json` 正文）与 F-02（info，写稿后外部状态推进：**J02 OS-109 已按用户 2026-12-23 裁定归档**于 auto-os `15cf838` 并向 PLAN-1419 移交 `OS109-HANDOFF-OPEN-ITEMS` 等未验/开放项；D06 最新冻结为 **`d06-r05`**（`plan-109-freeze.json` SHA `9bc0fa2219…`），其 `sources` 与 r03 全同、**仍钉 `auto-lang=6766cd8286`**；复审时 master `2e373aa1dad` 距批量收据 `3d0aafb620` 已 63 提交、距实测 `e8fbe95a9e` 仍 58 提交；`.retention/policy.json` 的 1418 `plan_status` 文字过时）。保留边界：AV 整组单次全绿未取得与 `D-1129-04` 冷 torch 预算风险、无 Spark S 侧 W/S `full` 双制方对照、桌面 GUI AC 未测、A2PY/Gen1/ARM64/PERF/`cargo t all` 未跑、J03（1419）仍 `drafting` 未接收。
- **next**: T-08 merge（AC-06），仅承接以下具名 pending closeout gates（详见 Review §9，含 owner 与完整关闭条件）：**CG-01 D06 采用落点**（owner T-08+D06 责任方：核对 merge 时最新 D06 freeze 的 `auto-lang` 钉版与 14 `.rs`/代码/锁差额，有变按受影响范围补验）；**CG-02 J03 接收回执**（owner T-08 送交 + PLAN-1419 责任方接收确认：归档前取得 J03 负责人可核验接收记录或用户具名裁定，逐条确认知悉 AV 整组非全绿/753 并集与 `D-1129-04`、D06 版本差、J03 V-04 单实例 `cargo t all` 到期批量及 J02 `OS109-HANDOFF-OPEN-ITEMS`；不得伪造已联签）；**CG-03 合入与 merge 并集/归档**（owner T-08：合入 master 不带他人 WIP、核代码零差与受影响冻结组并集/占用纪律、三项规范字段与路线/总表更新、`git mv` 归档并置 `status: archived`、归档时把本收据链接改为 `../../reviews/plan-1418.md`）；**CG-04 清理与登记**（owner T-08：折叠复审/merge 摘要进归档 Plan/报告，`wt-guard.ps1` clean 后删两个 worktree/`plan-1418-dev`/空组目录，对账删除本地 `D:/autostack/plan-artifacts/plan-1418/`，SSH 复核后删远端 `/home/visus/plan-artifacts/plan-1418` 空目录树，刷新 `.retention/policy.json`）。

### 2026-12-23 · stage: merge · PLAN-1418 r2 · T-08 · merge 落主、冻结并集与 CG 收口（归档）

- **落主与冻结身份（`landed`）**：主检出 `master` 由 `8b607017a93b8d0315d45791d906f23a231d03c7` `git merge --ff-only plan-1418-dev` 快进到 **`97e2fb4d0c5352cf2754506f7f468b0fc3a355e4`**（同步 merge 保留原提交身份，未 rebase 改写）。已验证 `reviewed_commit=efd7f857650f0276f248dafe572b8552cd0126e7` 与 Review 提交 `14923c75b37375a391a3d68ac06720a0388b1070` 均为 master 祖先，且两份文件字节与复审记录提交完全一致（`git diff --quiet 14923c75 97e2fb4d0c -- docs/reports/plan-1418.md docs/reviews/plan-1418.md` 为真）。本案分支相对原基面 `e8fbe95a9e` **自有代码改动为 0**（仅报告 189 行 + Review 287 行）。落主后 master 相对 `e8fbe95a9e` 的 3 个 `syntax-grammar`/`syntax-runtime` 代码文件差额来自另一计划 PLAN-1436（`e0ed4efab2`），已由下述 merge 并集覆盖验证。merge 并集跑完后 master 上其它会话后续又合入了额外 syntax 提交（如 `17617e9745`），非本案引入、不计入本案已测范围；本案落点 `97e2fb4d0c` 仍是 master 祖先。
- **merge 阶段受影响固定组并集（`97e2fb4d0c` 专树冻结、工作树全程干净）**　命令：`cargo t case-av-language-parity case-ac-language-parity case-a2r-language-parity ace-syntax ace-source --select-only`（rc=0），`--prepare-only --out <merge-union/prep>`（rc=0，**853.095 s**），`--run-prepared ... --out <merge-union/run>`（driver 墙钟 **309.245 s** / 包装 310.399 s，总 rc=1 因 AV 组横幅未过，`gate_passed=false`；`source_state == prepared_source_state == 115de8cc57128cb54c1b12006d069e9abb0163dce427924f47b44b52c230012b`）。运行前后 `HEAD` 均为 `97e2fb4d0c`、porcelain 均空；占用预检等待 **0.4 s**，未跑 Windows 的 Linux/WSL 腿，profile 为 dev/test（未用 release 跑测试），无隐式构建。

| merge 并集组 | executed / 结果 | 原条件排除 | invocation s | 结果说明 |
|---|---|---|---|---|
| `case-av-language-parity` | 753 选中：751 PASS + 0 FAIL + 2 ERROR（348 SKIP / 2003 NOT_RUN） | 同声明跳过 | (97.522, 2, 'FAIL') | 原组 FAIL 横幅保留；2 ERROR 均为 `D-1129-04`（`numpy-torch` 2968 ms、`torch-lr-computed` 3362 ms `execution-wall`） |
| `case-ac-language-parity` | **636 PASS**（348 SKIP / 2120 NOT_RUN） | 同声明跳过 | (96.08, 0, 'PASS') | outcome PASS、exit 0 |
| `case-a2r-language-parity` | **670 PASS**（348 SKIP / 2086 NOT_RUN） | 同声明跳过 | (94.563, 0, 'PASS') | outcome PASS、exit 0 |
| `ace-syntax`（覆盖 Plan 1436 语法差额组） | **184 PASS** | 0 | (5.307, 0, 'PASS') | outcome PASS、exit 0、errors 0 |
| `ace-source`（源前端消费方） | **1449 PASS** | 1（原条件） | (12.011, 0, 'PASS') | outcome PASS、exit 0、errors 0 |

  - **同 merge `source_state` 的 AV 逐键闭合**：用 `merge-union/prep/prepared.json` 同一批工具在原完整套件上隔离重放上述 2 例，**均第 1 次即 PASS**（`numpy-torch` duration **1930 ms** rc=0；`torch-lr-computed` duration **2506 ms** rc=0）。因此在 merge `source_state=115de8cc…` 上 AV **753/753 逐键 PASS 并集**成立（missing=0），同时保留 AV 单次整组横幅 FAIL 与首败原记录，绝不写成 `gate_passed=true`（与复审判断 1 范围裁定一致）。`merge-union/run/results.json` SHA-256 `8f69a9028702c19610f8b11ed10c308c5fb2f8912300368f37af90636bc39895`、`prepared.json` SHA-256 `271649cc5bb3491d718a6476459f350c6731d17ed109d1082bbc2c6d3f98a1cc`（merge 清理前原始大文件身份，关键数值已折叠于此）。
  - **宿主脚本差额补验（CG-01 第 2 条）**：另在同一 `97e2fb4d0c` / `source_state=115de8cc…` 跑 `cargo t ace-facade`（含 `auto-lang-ace-host` 与 `project_script.rs` 包）：`--prepare-only` rc=0 / **114.225 s**（占用等待 0.4 s），`--run-prepared` rc=0 / **38.948 s**（invocation 38.146 s），**253/253 PASS**（原 excluded 5、errors 0、`gate_passed=true`）。连同 `ace-av` 2625 PASS 覆盖 AV 缓存差额，14 个 `.rs` 差额均有同版覆盖依据。discovery 与 cleanup 未单独计时（与前面报告同口径，明确标为未单列）；本案 no new cases。
- **CG-01（D06 采用落点）关闭记录**：merge 时刻重新核对 `auto-os/docs/reports/` 下全部 freeze 文件（仅 `plan-108-freeze.json` 与 `plan-109-freeze.json`），最新为 **`d06-r05`**（`plan-109-freeze.json` SHA-256 `9bc0fa22193648f87f1c5117815795b5092bd807114ddc352898bea338f55c16`）。其 `sources` 与 `d06-r03` 逐仓完全相同，`auto-lang` 仍钉 `6766cd828653ed920bc33fd2aae0014c4f8eb9d8`。已复核 `6766cd8286..e8fbe95a9e` 的 **14 个 `.rs`（10 个非测试源码 + 4 个测试源码）** 差额，`crates/auto-lang/test/cases`、`Cargo.lock`、`scripts/` 的 diff 均为 0 行（3104 语料键不变）。结论：D06 正式钉版未变（仍 `6766cd8286`），本案实测在其上叠加 14 个已逐类实证覆盖的 `.rs` 差额进行，差额依据如上；本案无权重写 D06 冻结文件，D06 是否把主线后续源纳入下次重冻随 J03 裁定项移交。F-01 精确措辞一并按此（14 个 `.rs` = 10 源码 + 4 测试；`previous_result_sha256`/`reason` 位于 index receipt）记录。
- **CG-02（J03 接收与具名交接）处理记录**：J03（PLAN-1419）在归档时仍为 `drafting`、无激活接收方。本案已按仓内送交惯例在 `docs/plans/1419-m3-joint-milestone-signoff.md` §9 追加可核验的 **`stage: handoff · from PLAN-1418`** 交接条目（本提交与 1419 交接条目同一原子提交落盘，1419 文件 SHA 可由提交解析），完整具名移交：① Windows AV 非整组全绿、753 逐键并集与复审范围裁定及 OPEN `D-1129-04`；② D06 `6766cd8286` 钉版与 `e8fbe95a9e` 的 14 `.rs` 差额及上述 CG-01 结论；③ 到期批量 `covered_commit=3d0aafb620`（至本案落点 `97e2fb4d0c` 为 58 提交；至写本段时 master `0bcc4745b7` 为 **73** 提交，由 J03 V-04 在主检出单实例执行 `cargo t all`）；④ 用户 2026-12-23 裁定下 J02（OS-109）归档及 `OS109-HANDOFF-OPEN-ITEMS`（两 OPEN 债与各未验/受阻项）转交 1419（J02 归档不等于安装态全绿；J02 具名持有材料按原条款待 J03 阶段释放）。接收安排依据用户既有 2026-12-23 裁定（J01/J02 汇入 1419、OS109 项转交 1419 联签阶段裁定）与本案用户「完成计划1418」交付指令；**未写、也不冒称「J03 已确认/已联签」**，路线 J01 行与下条均明确「J03 联签待 PLAN-1419」。
- **路线/总表与排期文件边界（CG-03 第 3 条）**：已更新干净的 `docs/design/strategy/v06-m3-delivery-roadmap.md` J01 行与链接（标明 J01 本案签收归档与保留口径，J03 行注明已收 J01 送交件、联签待 1419，M3 里程碑不标完成）、`docs/roadmap-v0.6.md` M3 第六波链接/状态、`v06-m4-delivery-roadmap.md` 与 `1420` 中的 J01 归档链接。**`v06-m3-m35-execution.md` 未改动**：用户 2026-12-23 在 OS-109 明确裁定「auto-lang 侧排期文件暂不改动，留待 PLAN-1419 统一更新」，且该文件工作区另有其它会话未提交修改，两者均须保留。`1419` 与 `1418` 中对旧非归档路径的链接已改为归档路径。
- **规范与簿记终核**：三项规范字段 `supersedes_spec_components` / `new_spec_components` / `touched_goals` 保持 `[]`，无 `SD`、无 `specs.json` 写入、无遗留调试输出。`reviewed_commit` 与 Review 提交均在 master 上。下一原子步骤为归档提交后执行守卫清理与 `cleaned` 收据（见下节）。

### 2026-12-23 · stage: merge · PLAN-1418 r2 · `cleaned` 收尾收据（AC-06 完成）

- **Guarded worktree/branch 清理**：移除前 `pwsh -NoProfile -File D:/autostack/wt-guard.ps1` 对 `D:/autostack/.wt/lang-1418/auto-lang`、`auto-down` 与 `plan-artifacts/plan-1418` 三处均返回 **clean**（0 reparse point，未在树内建任何链接）。分支 `plan-1418-dev` 顶端 `97e2fb4d0c` 已核为 master 祖先，`git branch -d plan-1418-dev` 成功删除（was `97e2fb4d0c`）；`git worktree remove` 移除 auto-lang 专树（构建中间产物 `target/` 随之删除）及 `auto-down` 仓 detached `48cd962` 兄弟 worktree（经 `auto-down` 仓 `git worktree remove` rc=0），随后删除空组目录 `D:/autostack/.wt/lang-1418`；三路径与分支均确认不存在。
- **唯一暂存区删除与路径对账**：本地 `D:/autostack/plan-artifacts/plan-1418/` 在证据全部折叠入本归档计划 §9、`docs/reports/plan-1418.md` 与 `docs/reviews/plan-1418.md` 后整目录删除，删除 **51,564 文件 / 23,673 目录 / 11,209,899,417 B（约 11.21 GB）**，复核磁盘 `exists=false`。对账：本案全部脚本/测试/包输出仅使用上述登记 scope、专树 `target/`（随树删除）及固定组 `%TEMP%` 运行时目录（结果 `artifacts` 引用的 14 个 `tmcase-*` 路径实查现存 **0** 个，运行器已全部自清），未创建其它盘符目录、`D:/autostack-build`、外部安装副本或 `/tmp/askpass-1418.sh` 残留（临时 askpass 文件早已删除）。无新增具名 hold（`holds: []`）；J02 自己的具名持有材料属他计划 scope，按其原条款由 J03 阶段处理，本案未触碰。
- **Aunix 远端清理**：远端根 `/home/visus/plan-artifacts/plan-1418` 删除前复核其中文件数为 **0**（仅余 `auto-lang/bundles`、`auto-lang/runs` 空目录），已通过受路径校验保护的远端脚本删除整棵 `plan-1418` 目录树并确认 `verified_absent=true`；未触碰 `/home/visus/plan-artifacts/` 下其它计划目录。Aunix 开发来宾 `AutoOS-COSMIC` 保持正常开机运行且空闲（供后续 J03 使用），无本案测试进程残留。
- **登记表刷新与归档核验**：已刷新活跃共享登记表 `D:/autostack/plan-artifacts/.retention/policy.json`（`merge_closeouts` 追加 `status="deleted-at-merge (no holds)"` 并同步 `last_merge_closeout`/`last_refresh`，写入 `archive_sha256`、删除量与无 hold 记录）及本地索引 `.retention/policy.json`（1418 条目由 `scopes` 移入 `deleted_scopes`，`verified_absent=true`）。归档提交 `c8822655add651f1f7a0f477b592b33cc751f566` 已核 frontmatter `status: archived`、`current_step: 8`、`total_steps: 8`、T-01～T-08 全 `[x]`，31 个相对链接在提交 blob 中实测 0 断链；三项规范字段保持 `[]`。本 `cleaned` 节随最后一次簿记提交落 master。
- **批量到期检查（`auto-plan-regress` due-check 口径）**：本案编号 1418 非 10 的倍数，且 M3 具名里程碑出口未达成（J03 联签仍待 PLAN-1419 执行），故本案 merge **未触发新的 `cargo t all` 批量**，未改 `.last-batch-regression.json`。自上次批量 `covered_commit=3d0aafb620` 以来的累积窗口已按 V-05/CG-02 明确移交 1419 V-04 单实例执行与核收。

**AC-06 结论**：落主内容（报告、复审、零代码改动）与冻结身份核准完毕；merge 受影响并集（`97e2fb4d0c` 上 AC 636 PASS、A2R 670 PASS、`ace-syntax` 184 PASS、`ace-source` 1449 PASS，及同 `source_state` AV 753/753 逐键 PASS 并集与 `ace-facade` 253 PASS）有效；报告、路线 J01 行（与 J03 联签状态分开表述）、归档链接与 J03 送交条目齐全；归档与受守卫的专树/分支/材料根/远端/登记清理全部完成，无未闭本计划清理项。J03 联签与 D06 后续重钉裁定归 PLAN-1419（已在 1419 §9 具名送交）。

## 10. 待澄清事项

- D06 正式采用源是否随 J02（OS-109）重冻（如 r04）纳入 `e8fbe95a9e` 及以上提交，以及 J02/J03 对共同版本的正式确认回执：T-02 起按 `plan-108-freeze.json`（`d06-r03`）与代码等价映射冻结分母（2,174 语言声明格 / 3,104 总检查），实测在 `e8fbe95a9e` 完成，与 D06 冻结源有 14 个非语料/非锁代码文件差额，已交 J03/D06 责任方裁定（见 §9 与报告 §7.1）。
- 历史未声明、金样漂移或未解失败若涉及本期承诺，由语言及对应后端负责人明确修复或提交范围裁定。未获依据前保留缺口。
