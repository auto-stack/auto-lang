---
plan_id: PLAN-1418
status: executing
feature_name: M3 J01 · Windows 与 Aunix x64 语言候选签收
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-22
plan_revision: 2
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-ac, auto-a2r, auto-abi, stdlib]
current_step: 1
total_steps: 8
---

# [PLAN-1418] M3 J01 · Windows 与 Aunix x64 语言候选签收

## 0. 变更摘要

核对 D06 发行候选实际采用的语言版本，把 Windows 与 Aunix x86-64 的两份语言验收结论交给 [J03 联签](1419-m3-joint-milestone-signoff.md)。本轮只授权在 Windows 取号、起草。尚未授权实施或签收。

## 1. 目标

确认同一批 Auto 源在 AV、直接 AC 和 A2R 上的结果、副作用、诊断与资源释放符合各自承诺。逐项说明旧证据能否沿用、哪些差异已复验、哪些仍阻止交付。另交标准库、P0 所有权、P1 确定性回收与 B10 对照结论。

## 2. 架构方案

auto-lang 主责。先从 A09、B10 还原候选清单，再按 D06 的实际输入锁定本次分母。Windows 与 Aunix 分别核对和补验，可与发行仓、auto-os 的 J02 安装态验收并行。J01 与 J02 共享候选身份，分别向 J03 交件。M3 沿用这三个责任项，不重复立平台案。

## 3. 技术栈

Git、PowerShell 7、Python 3、Cargo 固定组、`auto-case`、Windows x64 MSVC、Aunix x86-64 原生环境。获准后按 [AGENTS.md](../../AGENTS.md) 建 `D:/autostack/.wt/lang-1418/auto-lang`、`plan-1418-dev` 与同组 auto-down。主检出只维护计划。登记 `D:/autostack/plan-artifacts/plan-1418/auto-lang/` 的负责人、用途、路径和在途状态，按轮次和平台隔离。不得用目录链接。

## 4. 需求分析与背景调查

依据[仓库总览](../specs/overview.md)、[M3 六波路线 §2.1 与 W6](../design/strategy/v06-m3-delivery-roadmap.md#wave-6)、[设计 78 §11](../design/78-v06-aace-and-product-architecture.md#m3-wave5)、[设计 83 过渡安排](../design/83-spark-native-linux-and-arm64.md#windows-acceptance)及[同版复验顺序](../design/strategy/v06-m3-wave45.md#freeze)。勘查基面 `aec4456a87`。A01～A09 和 B10 已归档，D06 的正式采用清单尚待交付。

| 历史输入 | 已有证据与本次核对重点 |
|---|---|
| [1375 语料](../reports/plan-1375.md)与 [1376 Windows](../reports/plan-1376.md) | 原候选 `9dc0f8c675` 为 47 文件、821 Case、3104 检查。AV 752 通过及 1 次墙钟错误，隔离重放通过。直接 AC 636 通过，A2R 670 通过。各端跳过、缺声明和首次错误保留。 |
| [1377 Aunix](../reports/plan-1377.md) | 最终交付 `e0b7ef36d1`，语言 2059 通过、0 失败、115 跳过，标准库 17/17。核原 67 个失败的修复、Python 环境和受检陷阱诊断。 |
| [1378 B10](../reports/plan-1378.md) | `12b0d32d61` 的 x86-64 控制台有同源对照，桌面直接 AC 只定位到阻断点。旧版豁免仅按原记录适用。 |
| [1338 安全验收](archive/1338-ace-memory-safety-acceptance.md)与[五仓修复复验](../reviews/m3-quality-2026-12-19.md) | 1338 的 P0/P1 范围另接 1360、1361 的 A2R 交付。五仓复验只覆盖 F1～F8。M3.5 及后续变更按 D06 是否采用逐项判断。 |

上述 1375/1376、1378 旧候选可在本机解析，但均非勘查基面的祖先。[1401 的历史核对](archive/1401-m35-windows-milestone-signoff.md)已记录同题提交的非文档差异。任务标题、相同退出值或计划已归档均不足以复用结果。

## 5. 详细设计

1. **冻结与追溯**　以[语言矩阵](../specs/auto-test-case/language-feature-matrix.md)定位承诺，从[公共套件](../../crates/auto-lang/test/cases/language.suite.ad)重新发现。按文件、Case、检查 ID、后端与配方比较源、兄弟文件、依赖和预期摘要。核对 Git 提交、锁、特性、工具、运行库、包、构建机、目标 ABI、执行机及系统代际。逐项列增删、改名、预期及适用性变化。旧提交不可得或输入等价性无法证实时重新制备、复验。
2. **分平台取证**　每项保留选择、实际执行、原始终态、复验、清理和责任人。跳过、未声明、未选、未执行、已批准差异分列。按相同输入和执行身份去重。Windows 只验本机，Linux 和 WSL 按裁定排除。Aunix 使用专用 x86-64 目标机，单列交叉制备与真实执行。ARM64、A2PY、AAC Gen1 不计入三端结果。
3. **差异回流**　按[债务表](KNOWN-DEBT-AND-RISKS.md)复核 D-1346-01、D-1361-01、D-1371-01、D-1375-01/02 与新增差异，列明是否影响本期承诺、原始反例、负责人和重验条件。语义、金样和运行时修复交原生产者。候选变化时回到受影响的 A09 或 D06 步骤，通知 J02、J03 重核。未解决的必验失败不得签收。
4. **交付**　在 §9 和拟新增的 `docs/reports/plan-1418.md` 保存可重建命令、两端分母、结论、边界及证据摘要。向 M4 交语义与 AGE 样本，M5 交编译入口，M6 交 Rust 服务、成本与反例，M7 交 Gen1 差异及未配对项。完整自举认证留 M7。归档时更新 M3 总表 J01 与版本路线的实际状态。

### 规范增量

本案按现有合同验收，不新增语言、后端或平台承诺。无规范增量，三项规范影响字段保持空。若须改变合同，先由责任方确认并另行立项。

## 6. 测试设计

**以下均待执行。** 在获准后的专树中令 `$P` 指向本案登记的新轮次绝对目录。每条命令检查退出码及真实子项，保存首次失败。准备、发现、执行、清理和总耗时分列。

**V-01 · 候选与分母。** 用 `git merge-base --is-ancestor`、`git diff --name-status` 和逐文件摘要核对旧版、当前版及 D06 采用版。按[1375 §6](archive/1375-m3-corpus-and-gen1-reconciliation.md)生成两份清单。对清单副本分别删键、重复键、替换预期摘要、把 RUN 改作 SKIP，须报出对应差异，原件可重建。

```powershell
$suite = (Resolve-Path crates/auto-lang/test/cases/language.suite.ad).Path
cargo build --locked -p auto-lang --bin auto-case
if ($LASTEXITCODE) { throw 'auto-case 构建失败' }
& ./target/debug/auto-case.exe identity-inventory --suite $suite > "$P/identity.json"
if ($LASTEXITCODE) { throw '检查清单生成失败' }
& ./target/debug/auto-case.exe migration-inventory --schema-version 2 --suite $suite > "$P/migration.json"
if ($LASTEXITCODE) { throw '迁移清单生成失败' }
```

**V-02 · Windows 三端。** 按[固定组](../../scripts/test-groups.toml)核对下列三个入口与子报告，直接 AC 核真实 AMD64 PE。按[1376 §6](archive/1376-m3-windows-three-backend-acceptance.md)在独立副本将 `av.parity.1078.baseline-value` 的退出预期从 14 改成 15，真实判定须失败，恢复后为 14。把同值记录换成 ARM64 ELF 必须拒作 Windows 证据。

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

**V-04 · Aunix。** 按[Linux 专组](../specs/auto-test-case/ace-linux-suite.md)和[标准库基线](../specs/stdlib/design/linux-validation.md)在指定制备机按[双宿主指南 §10](../guides/m35-spark-execution.md#s4d)执行 `python -B scripts/ace_linux_inputs.py --inventory "$P/migration.json" --out "$P/inputs.json"` 和 `python -B scripts/ace_linux_inputs.py --stdlib --out "$P/stdlib.json"`，核对独立预期和整文件摘要。

先用 `python -B scripts/prepare_ace_linux.py --out "$P/base" --zig $zig --elf-linker $elfLinker` 制备基础包。另建 pilot 包，以 1078、1085 两例在同代来宾实测 14、42 后再扩批。按 `inputs.json` 中各批的 `selector` 和完整 `args` 逐批选择 `--language-modules` 或 `--language-cases`，每批使用新目录。历史 12 批中泛型三批各 40 例，不可用整个模块替换，新增语料另核差额。标准库单独传 `--stdlib-spec "$P/stdlib.json"`。Spark 制备时另传 `--spark-toolchain "$P/x1/toolchain.json"`。交付后核对包和清单摘要。

在 Aunix 按对应包执行 `python3 -B "$B/ace_linux_suite.py" --bundle "$B" --revision "$REV" --manifest-sha256 "$SHA" --out "$OUT" --stage "$STAGE"`。变量分别取包绝对路径、冻结提交、清单摘要、独立新目录与适用阶段。核 hello、repl、discover、tests、language、stdlib，核对实际 x86-64 ELF、1078 返回 14、1085 多文件返回 42，以及标准库文件和网络观察。登记目标机输出路径、回收和残留。错修订或错摘要须在消费前拒绝。

**V-05 · 交接复算。** 按两平台原始记录核对 A09、B10 和 D06，复核实际声明、尝试次数及最终可用证据。删除一个必验实测或替换一份运行库摘要后须阻止签收。控制台成本注明环境、后端与依赖，桌面 GUI 没有同版实测时保留限制。按[批量收据](.last-batch-regression.json)向 J03 移交到期批次和未闭事项。

### 集中验收交接

按 D06 采用清单复核 1413-W 对语言生成、标准库与 ABI 的影响，核 W1/W2 的同版证据，变化或缺证时补验。T-05 保留 Aunix/x86-64 原生语言实跑，T-06 交 J03。与 J02 并行，独立于 W4 终签。

按 [分平台交接表](../design/strategy/v06-m3-m35-execution.md#handoff) 复算适用键 **1413-W**，只引用对应阶段的原始结果，归入既有分母。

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
- [ ] T-02 work · 接 T-01 和 D06 采用清单，用 `auto-case` 冻结两端键与依赖，交 J02、J03 确认共同版本。V-01，AC-01。
- [ ] T-03 work · 接 T-02，核 `scripts/test-groups.toml` 和 Windows 三组实跑及平台反控。V-02，AC-02。同步核本案集中验收交接项。
- [ ] T-04 work · 接 T-02，核标准库、P0/P1 和 A08 既有反例与真实消费者。V-03，AC-02。
- [ ] T-05 work · 接 T-02，按 `scripts/ace_linux_suite.py` 核制备、目标实跑与清理。V-04，AC-03。
- [ ] T-06 work · 接 T-03～05，复算差异，形成 §9 交接和 `docs/reports/plan-1418.md` 草稿。V-05，AC-04。
- [ ] T-07 review · 接 T-06，独立核实 V-01～05、遗漏、规避、告警、格式与三项规范字段，记录到 §9 和拟新增的 `docs/reviews/plan-1418.md`。AC-05。
- [ ] T-08 merge · 接 T-07 通过，复核冻结提交与必要组并集，核采用落点和 J03 接收，更新路线并归档。按守卫、材料登记与路径对账要求清理。V-05，AC-06。

## 9. 复审记录

### 修订前记录（以下旧排期按本节末尾的修订执行）

2026-12-20 · stage: new · PLAN-1418 r1 · outcome: pass · next: work（待执行授权）。仅完成起草。基面 `aec4456a87`，范围见 §0～8。获准后进入 T-01。尚无本案测试、独立复审或签收结果。

**2026-12-20 · 排期核对**　[顺序 5 · Windows](../design/strategy/v06-m3-m35-execution.md#windows)。J01 接 D06、A09 与 B10，核语言、三端、标准库、历史债和回归，和 J02 并行。 对应 D06 为 OS-108，J02 为 OS-109。 本次仅更新分工，未新增实测或签收。

### 2026-12-21 · stage: new · PLAN-1418 · revision: 2 · outcome: pass（仅分工修订） · next: work（T-01）

用户确认两台主机、四种系统与架构组合。原计划 r1 文本 SHA-256 为 `7eca2aa13ae89f812291dc9a012ac5c341daa7d26bd5e539f29d1bf9a185e745`。本次仅修订计划，未新增验证通过项。此前排期和等待条件保留作历史，当前按 §§4、6～8 及 [分平台交接表](../design/strategy/v06-m3-m35-execution.md#handoff) 执行。

接收 1413-W。保留原有验证和未决项，按本版分工完成目标环境的实测或签收核对。

采用版本、工具或场景变化时，原证据仅供对照，补验受影响项。本次修订不扩大执行、发布或环境操作授权。

**2026-12-22 · [排期同步](../design/strategy/v06-m3-m35-execution.md)**　Windows 主办，接 OS-108 冻结版本后与 OS-109 并行，交 1419。OS-106、107 已归档，UI-261 的 Win 归档回执待责任仓同步。S5b 的五份补案不增加本案语言分母。 本次未执行，既有验收要求与进度不变。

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

## 10. 待澄清事项

- 发行仓和 auto-os 提供 D06 的采用提交、依赖锁、工具链、运行库、包摘要与目标系统代际后，才能冻结 T-02。候选有变化时由相应生产者补交变更范围。
- 历史未声明、金样漂移或未解失败若涉及本期承诺，由语言及对应后端负责人明确修复或提交范围裁定。未获依据前保留缺口。
