---
plan_id: PLAN-1420
status: archived
feature_name: M3.5 S5d · Windows、Spark 与 Aunix 联合签收
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-24
plan_revision: 4
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-abi, auto-av, auto-ac]
current_step: 8
total_steps: 8
---

# [PLAN-1420] M3.5 S5d · Windows、Spark 与 Aunix 联合签收

## 0. 变更摘要

r4 按 2026-12-23 用户分工接收 Spark 的 [1445](1445-m35-spark-explorer-aac-term-repairs.md) 合并修复与 [OS-112](../../../auto-os/docs/plans/112-m35-spark-arm64-joint-revalidation.md) 集中复验。由 Win 统筹四环境联签，仍为草案 0/8。仅授权修订计划，未授权执行、发布、打标签或切换入口。

## 1. 目标

在同一份跨仓候选清单上，说明每项能力能在哪台主机开发、生成什么目标、由谁实测、失败后如何恢复。按证据给出可采用范围、保留入口、阻断项及 M4～M13 交接。缺必验结果时保持未签。

## 2. 架构方案

| 输入 | 原责任 | S5d 复核 |
|---|---|---|
| [W4 · 1401](archive/1401-m35-windows-milestone-signoff.md) | W1、W2、UI-278 交 Windows，OS-102 交 Aunix x64 命令、ABI、现场和 H4 | 接两份正式结论，反查来源及换版差额。沿用 W4 分工，W4 无须等待本案 |
| Spark ARM64 | S/X/D 各案与 1445 提供来源及修复版，OS-112 分交 Linux 和 Aunix 来宾证据 | 核同一来源与各自目标的加载、业务及回退，变基后逐项确认实际消费版本 |
| S5a/b、S5c、D7、L1/L2 | 清单和各产品交业务证据，计量、默认入口及实验各自给边界 | 重算覆盖和可比工作量，核采用条件，区分开发、安装、诊断与正式交付 |

## 3. 技术栈

Git、PowerShell 7、Python 标准库、[固定组表](../../scripts/test-groups.toml)、[分组审计](../../scripts/m35_group_audit.py)与[双宿主结果比较器](../../scripts/compare_ace_linux_results.py)。沿用各仓正式入口、报告与独立复审记录。

## 4. 需求分析与背景调查

依据[版本路线](../roadmap-v0.6.md#v06-m35)、[Design 83 §1、§2、§6](../design/83-spark-native-linux-and-arm64.md#delivery)、[联合分工](../design/strategy/v06-m35-delivery-roadmap.md#plans)和[交接指南 §9～10](../guides/m35-spark-execution.md#w-handoff)。沿[规范总览](../specs/overview.md)核[固定组与 D7](../specs/auto-test-case/fixed-regression-baseline-and-ownership.md)及[Linux 实测合同](../specs/auto-test-case/ace-linux-suite.md)。

- 历史取号前基面 `aec4456a87ae815b76cb589984aef439cc48e91e`。当时 45 单元中 38 归档，W 线五案与 S5b 在途，S5d 待立。本案补齐最后一个单元。W4 增量 06 的 236 键是早验分派，T-03 未冻结。合并复核的 4312 项不能代签候选。
- 2026-12-23 核清 44/45 个单元已有归档来源，W4 已归档 8/8，增量 21 共 221 通过、53 批准不适用、0 待验、0 受阻、0 失败。原始 OS-105 和首轮五案已归档。57 份主线跟踪文件中 54 份已归档，另有 1445、OS-112、本案三份草案。见[联合排期](../design/strategy/v06-m3-m35-execution.md#sequence)。
- [1397](../reports/plan-1397.md) 已交 Windows 与 Spark 双宿主制备对照。OS-100 交到 H3，现场 H4 归 OS-102。[1408](../reports/plan-1408.md) 的 174 组是当时盘点，[1409](../reports/plan-1409.md) 五类均维持原入口。执行时核实实际版本与新增触面。
- [M3 J01](archive/1418-m3-language-candidate-acceptance.md)、[M3 J03](archive/1419-m3-joint-milestone-signoff.md) 独立。本案不签 M3 发行、ARM64 Aunix 正式镜像、M7 自举或 ROS2 实板。

## 5. 详细设计

### 5.1 范围和候选

按 S 25、X 5、D 8、W 5、L 2 清点 45 单元。S5d 本身只记录联合结论，不给自己设前置签字。X4 的两份交付合一，S5b 各批合一，Notes-009 只计 S2e。修复案、未关联计划的变更、跨仓锁和 gitlink 按消费者补核，不增单元。按仓、完整计划名或提交、接口、目标和检查名逐键核对，旧号按 1401 §9 映射。

每仓固定完整提交、依赖锁、工具和特性、输入与预期、目标 ABI、实际加载件和系统代际。记录来源、执行机、结果摘要、审核人及回退。跨版复用须证明相关输入和消费路径等价。候选变化先撤回受影响项，交原责任方按新版本补验，保留首次失败与重放。归档案不重开。

### 5.2 两台主机、四种环境与产品

- Windows x64 MSVC 核 PE/COFF、Win64 DLL、AV、直接 AC、A2R 和原生 UI。Spark ARM64 GNU 核本机三后端、ELF、AAPCS64、X11 真窗及 AAC 已承诺范围。逐平台核源码、行为、拒绝与回收。保留 [1412](../reports/plan-1412.md) 的 CPython 文案差异及 D-1405-01 的直接 AC 异步限制，逐项核适用性与处置依据。
- 双宿主分别制备，Aunix x86-64 在同代环境执行。语言 musl、动态 provider GNU 2.38、桌面 GNU 2.42 分列。比较同源预期、装载和行为，按各自摘要验包。S4d 语言结果与 S4e 桌面发行分开。核 OS-102 V-09、COSMIC/Wayland 真实交互、安装恢复和 H4。L1 嵌套 Weston、L2 ARM 来宾仅按[实验范围](../design/strategy/v06-m35-delivery-roadmap.md#local-linux)采用。
- 从 [OS-101](../../../auto-os/docs/reports/m35-linux-product-inventory.md) 的 29 入口、28 产品出发，核增删与采用版本。[S5b](../design/strategy/v06-m35-delivery-roadmap.md#s5b) 本轮只签 Notes、Explorer、AutoTerm、Launcher、Settings 五款，Counter 单列。按适用格追 AV/A2R、独立窗/RQ 业务、退出重开、安装和恢复。只发射、构建失败或未装载均保留原状态。

接 [OS-110](../../../auto-os/docs/plans/archive/110-m35-spark-window-validation.md) 的首发工具、Notes 同版证据和 Term 重封。核 [Explorer-018](../../../auto-explorer/docs/plans/archive/018-m35-spark-window-file-operations.md) 第 64、66、70 行及第 68 行边界，[Launcher-006](../../../auto-launcher/docs/plans/archive/006-m35-spark-launch-receipts.md) 第 75、77、79 行，[Config-019](../../../auto-os-config/docs/plans/archive/019-m35-spark-window-settings-pty.md) 第 141、143、145 行。[OS-111](../../../auto-os/docs/plans/archive/111-m35-aunix-arm64-first-apps.md) 交首轮 S5b-K 目标制备、适用格和回退。OS-103 Counter 只作基准。

**本轮收件**　[1445](1445-m35-spark-explorer-aac-term-repairs.md) 交 Explorer AV 与 RQ、AutoTerm 目录与侧车及 AAC 1044 摘要的修复记录、冻结版本和两端影响。[OS-112](../../../auto-os/docs/plans/112-m35-spark-arm64-joint-revalidation.md) 交 Linux/ARM64 与 KVM/QEMU Aunix/ARM64 两张 20 格表，按目标分列实际业务与适用性。核 [UI-287](../../../auto-ui/docs/reports/plan-287.md) 后的 Linux 独立窗与 RQ，查 [OS-111 §6](../../../auto-os/docs/reports/plan-111.md) 所列 Notes 中文新增与读回、Explorer 打开与冲突、Config 页面内 PTY。原来宾 10 个 AV 开发轨排除保留适用依据。

**并行条件**　T-01 可从原始来源开始，和 Spark 两案准备并行。T-02、03 并行，T-04 可先清点旧案与 Win 端；待 1445 最终版本与 OS-112 正式报告交齐，再核变基、锁、工具和包差异，补本端受影响项。Win 不签发 ARM64 计划的归档许可。M3 有条件联签、D06 冻结和原批次失败仍按 [1419](../reports/plan-1419.md) 记载。另核 Config-020 收尾及冻结源可取得性，缺源码时核可复建映射与制品。

按 [M8 后清单](../../../auto-os/docs/plans/DEBTS.md#os105-after-m8)核原 98 行等于首发 9 行加非首发 89 行。后者原判 6 失败、1 阻塞、82 未验，M8 完成后处理，当前只核归属与延期依据。不得计为通过、从历史删除或冲抵其他平台必验。原 W3a 的 15 个待验键已在 W4 闭项。

### 5.3 计量与判定

按平台、后端、产品分别列承诺、启用、实跑、通过、批准差异、失败与未验，按真实执行身份去重。列冷建、重建、局部改动、发现、热测、清理、排队和总时长，注明内存峰值口径、磁盘与图形负载。缺同版权重只报可比子集。按 D7 分列可改用 Spark、Spark 主办并保留对端验证、沿用原入口。无可切换项可以成立。

全部必验项通过、例外有据、真实回退可用、分平台独立复审齐全后才形成待审结论。交付时拟更新 [M3.5 路线](../design/strategy/v06-m35-delivery-roadmap.md#s5d)及[总路线](../roadmap-v0.6.md#v06-m35)的实际范围和交接，不自动切换主机或创建标签。

### 规范增量

本案复核现有合同。未计划修改产品、公开接口或测试规则，故无 SD 项。结果和限制写入 §9。发现实现问题交责任仓修复后再核，不能在本案改金样或缩小分母。

## 6. 测试设计

以下均未执行。获准后，`$P` 指本机登记的该轮新目录，`$Base` 与 `$Candidate` 为各仓上次已验提交和本次候选。按仓运行前两条，后两条在语言仓候选专树运行。

```powershell
git diff --name-status $Base $Candidate
git ls-tree -r --name-only $Candidate -- docs/plans
cargo t --list
python -B scripts/m35_group_audit.py --out "$P/groups.json"
```

| ID | 拟核路径与正例 | 失败判据与反控 |
|---|---|---|
| V-01 | 从 Git 和路线分别核来源与实际键集合，核 45 单元和产品差额 | 副本删一项再复制同号异案补数，必须定位缺失与重复 |
| V-02 | 抽查 W4 两端原始终态及 Spark 同源消费者，核 SHA、平台、执行数与清理 | 换锁、错目标、零执行、隐藏首败或用 L1/L2 代 x64 均拒收 |
| V-03 | 按[指南 §10](../guides/m35-spark-execution.md#s4d)以独立输入、标准库和索引摘要运行完整比较。核 1397 原 12 批 2174 格中 2059 执行、115 具名跳过，另 17 个标准库格，新差额另列 | 缺一宿主、换代或坏包均拒绝。核旧 Windows 制备包未损、Hello 与多文件 pilot 恢复实跑 |
| V-04 | 按 §5.2 核 9 + 89、1445 版本、OS-112 两张 20 格表、S5b-K、OS-102 V-09、现场与 H4 | 错将延期计通过、Counter 代五款、Linux 证据代来宾、错架构、仅 SSH、仅首帧、仅 H3、开发窗代安装或漏业务子项均不得签收 |
| V-05 | 对照 1408、1409 核权重、移交和回退。失配准备清单副本应拒绝，原入口同输入重跑应通过 | 重试双计、缺对端权重仍报总体比例、原入口不可用仍建议切换均不接受 |
| V-06 | 冻结后复核所有变更、分平台复审与下游交接，复算终态 | 注入一条未解释跳过或未闭必验失败，结论须保持未签 |

对变更或缺证项，由对应平台在隔离树按实际触面核完整固定组。按 `cargo t <组名> --prepare-only --debug-tools --out <准备目录>` 制备，再用同组名与 `--run-prepared <准备目录>/prepared.json --out <新目录>` 重放。Windows 示例组为 `ace-syntax ace-source ace-a2x`，Native、AV 与 ABI 按 1400 §9 核适用集。Spark 示例组为 `ace-spark-platform-io ace-spark-av ace-spark-a2r ace-spark-stdlib`。核逐例终态、`child_validation` 与 `gate_passed`。UI、OS 和应用沿用责任仓入口。Windows 排除 Linux/WSL，Linux x64 执行归 Aunix。正式压力另排。

### 集中验收交接

用 W4、S5b（含 1445、OS-112）、S5c、D7、L1/L2 和原规定输入核同版。分列 Spark 的 Linux/ARM64、KVM/QEMU Aunix/ARM64 与 Win 的 Windows/x86-64、Aunix/x86-64。原有双宿主制备和 x86-64 实跑仍须逐项验证。T-05 核未覆盖、拒绝与回退。

按 [分平台交接表](../design/strategy/v06-m3-m35-execution.md#handoff) 复算适用键 **S5b-K、S5b-W、S5b-A、1413-W**，只引用对应阶段的原始结果，归入既有分母。

记录来源提交、工具和包、系统/架构、预期、实际、失败重放及负责人。移交时状态为待核，已有同版证据核实后可复用。原始分母、排除依据和未执行项单列。缺件、零执行、其他架构通过均不能抵扣。

## 7. 验收标准

| ID | 阶段 | 关闭条件 |
|---|---|---|
| AC-01 | work | V-01、02 覆盖清单与候选一致，每项有来源、目标、负责人和适用依据 |
| AC-02 | work | V-02～04 两台主机、四种环境和产品的必验终态齐全，装载、拒绝、回退及 H4 可复核。核 §6 交接范围和两份新增来源的版本、例外与业务明细。 |
| AC-03 | work | V-05、06 成本可复算，未决必验为零，例外和原入口有据，明确后续能力边界 |
| AC-04 | review | 独立复核 AC-01～03 及全部反控，核各平台独立复审、遗漏、延后与规范影响 |
| AC-05 | merge | 冻结后差额已闭，必要并集与里程碑批次有据，联合记录、交接、归档及清理完成 |

**集中验收通过条件**　上述本案适用项逐项有可复算的同版通过证据或明确范围裁定。首败需具名修复和重验。独立复审确认无漏项后方可归档或签收。

## 8. 执行步骤

获准后使用 `D:/autostack/.wt/lang-1420/auto-lang` 和 `plan-1420-dev`，登记 `D:/autostack/plan-artifacts/plan-1420/auto-lang/<round>/`。跨仓仅收同版结果。各步在主检出本案 §9 追加命令、退出码、摘要、限制及下一步。

- [x] T-01 · work · 授权后核 §4 与各仓 Git，按 §6 建立分仓清单，可与 Spark 两案准备并行，记录初始版本与后续差额。V-01，AC-01。
- [x] T-02 · work · 接 T-01，对照 1401 §9 和 Spark 各案，核唯一键、真实进程与变更影响。V-01、02，AC-01。
- [x] T-03 · work · 接 T-01，按 1397 §9 与指南 §10 复核双宿主、同代执行、错件拒收与回退。V-03，AC-02。
- [x] T-04 · work · 接 T-02，先核 OS-101、首轮五案、延期清单、OS-102、L1/L2 和 W4。收 1445 最终交付和 OS-112 正式报告后核同版、集中验收键与未闭项，补 Win 两环境差额。V-02、04，AC-02。
- [x] T-05 · work · 接 T-03、04，复算 1408、1409，核修复重放与回退，交 §9 分平台结果及 M4～M13 采用表。V-05、06，AC-03。
- [x] T-06 · review · 接全部 work，独立复核 V-01～06，抽查真实结果和变异拒绝，记录遗漏、告警、规范影响与结论。AC-04。
- [x] T-07 · merge · 复审通过后重核冻结差额与受影响完整组并集。按 `docs/plans/.last-batch-regression.json` 核覆盖，在主检出单实例落实十号和里程碑 `cargo t all`，同版去重，保留原排除。核 1445 的 AAC 身份差额和原 43 项，保留 1419 批次首败。V-06，AC-05。
- [x] T-08 · merge · 接 T-07，完成联合记录、路线交接与归档，摘要入 §9。核实材料归属、占用与实际路径，更新登记，按仓规经 wt-guard clean 后清理本案树。AC-05。

## 9. 复审记录

### 修订前记录（以下旧排期按本节末尾的修订执行）

2026-12-20 · stage: new · PLAN-1420 r1 · outcome: pass · next: 待用户确认 §1～8 并授权 work。仅完成取号和草案静态核对。未建立实施树，未构建、运行测试、签收或打标签。

**2026-12-20 · 排期核对**　[顺序 独立终签 · Windows](../design/strategy/v06-m3-m35-execution.md#windows)。S5d 接 W4、S5b、S5c、D7、L1/L2 及同版证据，核三机、拒绝和回退。与 M3 的 J03 分开。 S5b 汇总计划为 OS-105。 本次仅更新分工，未新增实测或签收。

### 2026-12-21 · stage: new · PLAN-1420 · revision: 2 · outcome: pass（仅分工修订） · next: work（T-01）

用户确认两台主机、四种系统与架构组合。原计划 r1 文本 SHA-256 为 `40d2172ffc3f1096e6aa1847e098076ac8d3c4dd1d119d5818f3a1969d08bb1d`。本次仅修订计划，未新增验证通过项。此前排期和等待条件保留作历史，当前按 §§4、6～8 及 [分平台交接表](../design/strategy/v06-m3-m35-execution.md#handoff) 执行。

接收 S5b-K、S5b-W、S5b-A、1413-W。保留原有验证和未决项，按本版分工完成目标环境的实测或签收核对。

采用版本、工具或场景变化时，原证据仅供对照，补验受影响项。本次修订不扩大执行、发布或环境操作授权。

### 2026-12-22 · stage: new · PLAN-1420 r3 · outcome: pass · next: work（待执行授权）

仅修订 §4～8 的产品范围、收件与反控。新增五案均归 S5b，单元总数不变。用户明确将其余 89 行推至 M8 完成后。保留 r2 记录，无已执行项需撤销，无新增实测结论。以本次提交的 r3 正文为基准。

### 2026-12-23 · stage: new · PLAN-1420 r4 · outcome: pass · next: work（待实施授权）

承接用户指定的两份合并计划，修订 §§0、2、4～8 和交接次序，更新五个已归档来源链接。保留 r1～r3 记录与 8 步分工，原 45 单元和四环境义务不变。以首次提交的 r4 §1～8 为规划基准。未执行或签收，新增实测数为零。

### 2026-12-24 · stage: work · PLAN-1420 r4 · outcome: blocked · next: wait Spark PLAN-1445 & OS-112, then resume T-03..T-08

- **实施树与材料区**：专树 `D:/autostack/.wt/lang-1420/auto-lang`（分支 `plan-1420-dev`，基面/当前 `e20293713ee9e95839a65cb5a9727c490e2d7cd3`，匹配 `origin/master`）；同组 `auto-down` detached `c4c9e89`；材料登记 `D:/autostack/plan-artifacts/plan-1420/auto-lang/r01/`（`.retention/policy.json` 第 396 条，`status: in-flight`，保留待续跑）。未改动主检出既有无关未提交文件，未执行 Linux/WSL 用例，未修改 `contract-profile.tsv` 或签收归档。
- **已完成（T-01、T-02）与离线完成项（T-03～T-05 Part A）**：
  - **T-01（`[x]`）**：`t01/audit_t01.py`（`3.8984s`）核 12 仓 HEAD/锁/非文档差额、冻结引用（`auto-lang:keep/d06-r03-source=6766cd8286...`、`auto-launcher:keep/d06-r03-source=1e379d9d3a...`、`auto-explorer:os-108-explorer-r03-source=dc4605ad80...`、`auto-explorer:codex/os-108-explorer=886dabe7fc...`、`plan-109` ISO/r05 在盘）、45 单元（S=25/X=5/D=8/W=5/L=2，44 有归档来源）、57 跟踪文件（54 归档 + 3 草案：`PLAN-1445`、`OS-112`、`PLAN-1420`；核出 `UI 276` 双文件并存）；V-01 正例、删 `X3`+重 `X4`（维持 45）、重 `X4` 文件（维持 57）及恢复均通过。专树 `m35_group_audit.py --out t01/groups-wt.json`（`rc=0`，`16.564s`）：174 组（`case=82/nextest=81/python=11`、`ace=126/legacy=48`、`candidate_runnable=43/mixed_split_required=106/platform_exclusive=15/unknown=10`、`all=true:36/false:138`），`config_sha256=2f9da79214a3ce067cbb3fb9e83559b7d4288b28cecb0d87813bddc824190eba`，`toolchains_sha256=1ff16dd1b5fd57cf29962c01129cb5fc41672f26842fb4918c499e1fc2949b87`。`scripts/fixed-tests.py --list`（`rc=0`，`175` 行，`0.164s`）；`cargo t --list` 因并发 Cargo 占用延后。
  - **T-02（`[x]`）**：`t02/audit_t02.py`（`0.014s`）核 [1401](archive/1401-m35-windows-milestone-signoff.md) 归档 8/8、增量 21 终账 274 键（221 通过、53 批准不适用、0 失败/待验/受阻；W1 47/0、W2 47/1、W3a 57/2、W3b 70/50；SHA `80a0bddd...`）、Windows `1403..1406→1414..1417` 与 Spark `1403..1406` 映射、54 份 Spark 归档计划（均有 SHA 与清理说明）、1419 后 `auto-lang` 13 处非文档变更归类（`a2r-std`、`a2x-rust`、`auto-text-core`、`av-core/widget_host`、`core/widget_host_ops`、`website/`）；V-02 全反控（换锁/错目标/零执行/隐藏首败/L1 与 L2 代 x64）及恢复均通过。
  - **T-03 离线（`[ ]`，待 `auto-case` 与活体 VM/`VM_LD`）**：`619b02003a`/`3039b72690..HEAD` 在 `language.suite.ad` 与全部 `.case.ad` 零差异，仅 `contract-profile.tsv`、`ab-obligations.tsv`、`ace_linux_resources.py`、`ace_linux_suite.py`、`compare_ace_linux_results.py` 有差；`ace_linux_inputs.py --stdlib`（`rc=0`，`0.145s`，5 例 17 行）精确复现 1397 SHA `e66358ac70f935c669dcf12abb9b85f4df9662b24054dad55628cd49b28d6d85`；`prepare_ace_linux.py --help`（`rc=0`）原入口完好；5 套 `ace_linux` Python 单测 45/46 通过（1 项 POSIX 跳过）；`t03/v03_controls.py`（`0.7451s`）4/4 命令行拒收通过。只读探测 `192.168.68.16` 返回 `Permission denied (publickey,password)`（`rc=255`），`.tools` 与 `plan-artifacts` 下无缓存 `ld.bfd`。
  - **T-04 Part A 离线（`[ ]`，待 `PLAN-1445`、`OS-112` 与 Win Cargo 增量组）**：`t04/audit_t04_prehandoff.py`（`6.0326s`）核 OS-105 `146 = 48 + 9 首发 + 89 M8 后延期（82 未验 + 6 失败 + 1 阻塞，零重叠）`、6 份首轮报告（OS-110/Explorer-018/Launcher-006/Config-019/OS-111/UI-287）、OS-111 矩阵 20 格（10 A2R 通过 / 10 AV 排除，含 §6 三项缺口）、四交接键与 V-04 全部 9/9 反控通过。`check_d06_candidate.py`（`plan-109-freeze.json` + `--stage .../d06-pack/stage` + `--rollback D:/autostack/plan-artifacts/plan-106`）：**`EXIT=0`、`16.151s`**（`rollback: 22 D04 inputs match SHA256SUMS`，`apps: 6, payload_files: 35, index_sha256: bbbede5c0438f08bf8a4363a260bd2b4491126478793b3fcd70ff8792776db50`）。`fixed-tests.py a2r-std auto-text-core ace-a2x ace-syntax --select-only`（`rc=0`，`0.167s`）。
  - **T-05 Part A 离线（`[ ]`，待 T-04 与 V-05 `ace-syntax` 实跑回退）**：`test_m35_group_audit.py` 7/7 通过（`101.737s`）、`test_m35_windows_regression.py` 13/13 通过（`1.702s`）；`t05/audit_t05_v05_v06.py`（`0.0028s`）核 1408/1409 五类均维持原入口、V-05/V-06 反控全过，**实时状态判为 `unsigned`**（阻塞项：`unclosed_mandatory_fails=6`、`prereq_not_done:PLAN-1445=drafting`、`prereq_not_done:OS-112=drafting`、`open_blocking_debt:D-BATCH-1419-AAC-ROADMAP-PIN`）。
- **本会话测试与检查耗时表**（无新增仓内测试用例；机器持续存在他会话 Cargo/rustc/nextest 并发占用超过 12 分钟，累计等待检查 >5 分钟，未启动任何本案 Cargo 编译/测试）：

| 检查范围 / 模块 | 结果与数量（执行/排除） | 准备/构建 | 发现 | 测试 | 清理 | 总墙钟 |
|---|---|---:|---:|---:|---:|---:|
| `t01/audit_t01.py`（含 V-01） | PASS（12 仓、45/57、V-01 4 控） | 无 | 未分列 | 未分列 | 含在内 | `3.8984s` |
| `m35_group_audit.py`（专树 `groups-wt.json`） | PASS（174 组，`rc=0`） | 无 | 未分列 | 未分列 | 无 | `16.564s` |
| `fixed-tests.py --list` | PASS（175 行，`rc=0`） | 无 | 未分列 | 未分列 | 无 | `0.164s` |
| `t02/audit_t02.py`（含 V-02） | PASS（54 Spark 案、V-02 8 控） | 无 | 未分列 | 未分列 | 无 | `0.014s` |
| `ace_linux_inputs.py --stdlib` | PASS（5 例 17 行，SHA 同 1397） | 无 | 未分列 | 未分列 | 无 | `0.145s` |
| `test_ace_linux_inputs.py` | PASS（5/5，0 排除） | 无 | 未分列 | `0.002s` | 含在内 | `0.179s` |
| `test_ace_linux_admission.py` | PASS（10/10，0 排除） | 无 | 未分列 | `0.115s` | 含在内 | `0.648s` |
| `test_compare_ace_linux_results.py` | PASS（15/15，0 排除） | 无 | 未分列 | `0.752s` | 含在内 | `0.922s` |
| `test_spark_ace_linux.py` | PASS（11/12，1 POSIX 跳过） | 无 | 未分列 | `0.134s` | 含在内 | `0.401s` |
| `test_ace_linux_resources.py` | PASS（4/4，0 排除） | 无 | 未分列 | `0.003s` | 含在内 | `0.172s` |
| `t03/v03_controls.py`（CLI 负控） | PASS（4/4 拒收） | 无 | 未分列 | 未分列 | 含在内 | `0.7451s` |
| `t04/audit_t04_prehandoff.py`（含 V-04） | PASS（146=48+9+89，V-04 9/9） | 无 | 未分列 | 未分列 | 无 | `6.0326s` |
| `check_d06_candidate.py`（`d06-r05` + `D04`） | PASS（`apps:6`，22 回退项，`rc=0`） | 无 | 未分列 | 未分列 | 无 | `16.151s` |
| `fixed-tests.py --select-only`（4 组） | PASS（只读预览，`rc=0`） | 无 | 未分列 | 未分列 | 无 | `0.167s` |
| `test_m35_group_audit.py` | PASS（7/7，0 排除） | 无 | 未分列 | `101.525s` | 含在内 | `101.737s` |
| `test_m35_windows_regression.py` | PASS（13/13，0 排除） | 无 | 未分列 | `1.431s` | 含在内 | `1.702s` |
| `t05/audit_t05_v05_v06.py` | PASS（V-05/06；实态 `unsigned`） | 无 | 未分列 | 未分列 | 无 | `0.0028s` |
| Win Cargo 增量组 / `auto-case` / V-05 `ace-syntax` 回退 | NOT_RUN（并发占用 >12m + 待 Spark 候选） | — | — | — | — | — |

- **收据 SHA-256（`plan-artifacts/plan-1420/auto-lang/r01/`）**：`t01/inventory.json` `3136df463b83a56deb08bb7b760d4fa6b28ee1d28cdfe459c71d37729aa11e84`、`t01/groups-wt.json` `866b0c73efc816f4c595bf86d971e5209a0f78589de31e8fc694c628d991dc1c`、`t01/v01-controls.json` `94dfff076893a1501b2f52cade0c96023a059246edfefd5fcc938308b1c65a87`、`t01/fixed-tests-list.txt` `defaff80b76e06c6984960eb1683868fbd2da0f9e198415a392ab223b0e2a481`、`t02/reconcile.json` `611597f784746f9a313a472ef8c229fa03b4576ace591ea63645561e01823f12`、`t02/v02-controls.json` `f4d6a5d2fd6dabbd2de7633b91ba649a53f077a2410f081b8c0a89192279b55c`、`t03/stdlib.json` `e66358ac70f935c669dcf12abb9b85f4df9662b24054dad55628cd49b28d6d85`、`t03/v03-controls.json` `c2233e4ba8cc180988c1320d87730e0cb1872bcdfa70124f8dab678eeb4ebd97`、`t04/prehandoff.json` `5c67c87c57b055ed45d4bc2f0cba95d8d2d41c1087faf9431d8f02a68f88d3e7`、`t04/v04-controls.json` `9ba89caf81bcbcb1c2801cad22952ca2d7d663bd9629b51d8df0c7e6aa1e526a`、`t04/select-only.json` `2eb9978be7defa125f8cf9f3b4cc98a473e1a992ff1abf45ab969d336a1bde58`、`t05/audit-v05-v06.json` `7119faf6684dfd95c919feefcfa3f35602deec10420f5cd97a4ae29170eba410`。
- **阻断条件与外部注记**：
  1. `PLAN-1445`（`docs/plans/1445-m35-spark-explorer-aac-term-repairs.md`）在本地与 `origin/master@e20293713e` 仍为 `drafting 0/8`，缺 Explorer AV/RQ 修复、AAC 1044 `contract-profile.tsv` 钉更新（`D-BATCH-1419-AAC-ROADMAP-PIN` OPEN：`788A30D4072F37B0` vs `AD89A6904D953C7A`）、AutoTerm 目录/侧车绑定与 `docs/reports/plan-1445.md`。
  2. `OS-112`（`auto-os/docs/plans/112-m35-spark-arm64-joint-revalidation.md`）在本地与 `origin/main@1af2491833` 仍为 `drafting 0/8`，缺 Linux/ARM64 与 KVM/QEMU Aunix/ARM64 两张 20 格表及 `auto-os/docs/reports/plan-112.md`。
  3. T-03 活体 Aunix x86-64（`192.168.68.16` 拒连 `rc=255`）与缓存 `VM_LD` 不可用；本机 Cargo 并发占用持续 >12m，未跑 `cargo t --list`、`auto-case`、Win 增量固定组与 V-05 `ace-syntax` 实跑回退。
  4. 注记：支撑案 `Config-020` 在 `auto-os-config` 为 `execution_done 6/6`（未归档）；`auto-os-distro` 本地 HEAD `936e5b7b3d` 未推送至远端 `main`（`1097f41c9e`）。

### 2026-12-24 · stage: work · PLAN-1420 r4 · Win Cargo 增量、auto-case 对账、Cargo.lock 漂移发现与 V-05 回退演练

- **占用等待与专树修复**：本机并发 Cargo/rustc 于 `01:29:34` 清空（累计等待约 25m，其中本续轮约 14m）。同时将 WSL `new-wt-group.sh` 写入 `.wt/lang-1420/{auto-lang,auto-down}/.git` 与 `.git/worktrees/{auto-lang3,auto-down4}/gitdir` 的 4 处 `/mnt/d/` 指针修正为 `D:/autostack/`，原生 Windows `git` 正常。
- **新发现阻塞项（`master@e20293713e` `Cargo.lock` 漂移）**：提交 `4eac70aa57107b8fff9f05ee63e15c78f2f7fbb0`（`fix(plan-041)`）向 `crates/a2r-std/Cargo.toml` 新增 `chrono = { workspace = true }` 但未同步 `Cargo.lock`，导致 `cargo build --locked -p auto-lang --bin auto-case` 与 `cargo metadata --locked` 均退 `101`。本案为只读签收案，未提交锁修改；下方实跑在专树内临时执行一次 `cargo metadata --offline`（唯一差异为 `a2r-std` 下新增 1 行 `+ "chrono",`，diff SHA `42a4ce913fdd4511a47d2b1096e9e38fe2fcf316f27403b4d7785407084c9d9a`），完成后已还原 `Cargo.lock` 至原值 `5808A67E99459D7142C40ACE3CA1022B62340841A8E63E108CCB2B872D611C40`（`git status --short` 为空）。最终冻结签收前需由责任方先同步主线 `Cargo.lock`。
- **实测结果（无新增仓内用例，全部 debug/dev 增量）**：
  - **`cargo t --list`**：`rc=0`，`175` 行，`0.793s`（`t01/cargo-t-list.txt`）。
  - **T-03 `auto-case` + `inputs.json` 全量对账**：构建 `147.892s`（`rc=0`）、`migration-inventory` `7.847s`（`rc=0`）、`ace_linux_inputs.py` `0.520s`（`rc=0`）。**与 [1397](archive/1397-m35-spark-aunix-language-bundle.md) §9 及 [1419](../reports/plan-1419.md) §4.1 逐字节一致**：`47` 作者、`2174` 行（`2059 RUN` + `115 SKIP`）、12 批 + `pilot`、`keys_sha256=180bc7865bed175fe2f09c6d29d573612737110d7b6252061f1bbbbd3000bf30`、`semantic_sha256=2f559ee118efa3b0fa407606101f5768e8179d399598987e528564fe0c185335`、`suite_sha256=939069704eed636a827215f41f16c573c8f8ffbad6deca5a2764b5f7eccc66cc`、`inputs.json` 文件 SHA `6f4390a5d02554c8ee3adfd6eabbd504470c627d76cd6efc95ca9594d33257fd`（`input_sha256=26d41c7a...`）。
  - **T-04 Part A Win 增量固定组与定向单测**（覆盖 1419 后 `73cafd8f87..e20293713e` 全部代码变更）：
    - `a2r-std` + `auto-text-core`：`rc=0`，`gate_passed=true`，`119/119` + `72/72`（排除 3 项 ignored 基准），驱动 `55.026s`，墙钟 `56.278s`，`results.json` SHA `c46582d2f2a2ae9b3f3abfd95b2b8b95758306e635f3b62541eececd77d3c7d2`。
    - `ace-a2x`：`rc=0`，`gate_passed=true`，`719` 执行 / `15` 排除；准备 `392.775s`（驱动 `391.427s`，`prepared.json` SHA `605c97b4...`），运行 `123.767s`（驱动 `122.627s`，`results.json` SHA `ad7b9c6a...`）。
    - `plan120_widget_host`（`ace-core` + `ace-av`）：`rc=0`，**14/14 PASS**（跳过 3,884），执行 `0.215s`，运行墙钟 `2.247s`（编译与 list 阶段约 `4m38s`）。
  - **T-05 Part A V-05 Windows `ace-syntax` 真实回退演练**：
    - 准备：`rc=0`，`116.644s`（驱动 `115.942s`），`prepared.json` SHA `796159a0517d5d0d984ee617a4ff2a48551ce85e6fc9cc04c1f6fd9c207943b8`。
    - 候选：`rc=0`，`gate_passed=true`，`185/185 PASS`（排除 0），驱动 `7.994s`，墙钟 `9.123s`，SHA `cb7b17a5...`。
    - 篡改副本（`config_sha256="0"*64`）：**`rc=2`**，`0.371s`，输出 `PREPARATION_REQUIRED: fixed configuration changed since preparation`，原 `prepared.json` SHA 未变。
    - 回退重放：`rc=0`，`gate_passed=true`，`185/185 PASS`（排除 0），驱动 `9.041s`，墙钟 `10.141s`，SHA `8f679610...`。

| 检查范围 / 模块 | 结果与数量（执行/排除） | 准备/构建 | 发现 | 测试 | 清理 | 总墙钟 |
|---|---|---:|---:|---:|---:|---:|
| `cargo t --list` | PASS（175 行，`rc=0`） | 无 | 未分列 | 未分列 | 无 | `0.793s` |
| `auto-case` + `ace_linux_inputs.py` | PASS（47 作者 / 2,174 行 / 115 跳过） | `147.892s` | `7.847s` | `0.520s` | 无 | `156.259s` |
| `a2r-std` + `auto-text-core` | PASS（119 + 72 执行 / 3 排除） | 含在内 | 未分列 | `55.026s`（驱动） | 含在内 | `56.278s` |
| `ace-a2x`（`--prepare-only` / `--run-prepared`） | PASS（719 执行 / 15 排除） | `392.775s` | 未分列 | `122.627s`（驱动） | 含在内 | `516.542s` |
| `plan120_widget_host`（`ace-core` + `ace-av`） | PASS（14/14，3,884 跳过） | ~`278s`（含 list） | 含在内 | `0.215s` | 含在内 | ~`280s` |
| V-05 `ace-syntax` 候选 + 篡改 `rc=2` + 回退 | PASS（185/185；篡改拒收 `rc=2`；185/185） | `116.644s` | 未分列 | `7.994s`/`0.371s`/`9.041s` | 含在内 | `136.279s` |

- **远端复核（2026-12-24 01:52）与剩余阻断**：`auto-lang origin/master=e20293713e`、`auto-os origin/main=1af2491833` 均无新提交。`status` 维持 `executing`（`current_step: 2/8`，`T-01`、`T-02` 已闭合，`T-03`～`T-08` 未勾），等待：**① Spark `PLAN-1445`（`drafting 0/8` + `D-BATCH-1419-AAC-ROADMAP-PIN`）；② Spark `OS-112`（`drafting 0/8`）；③ 主线 `Cargo.lock` 同步（`4eac70aa57`）；④ T-03 活体 Aunix x86-64 / `VM_LD` 窗口（或复用裁定）**。

### 2026-12-24 · stage: work · PLAN-1420 r4 · 用户裁定入账（T-03 闭项与暂停等待 Spark）

- **裁定 A3（T-03 闭项，`[x]`）**：基于 `language.suite.ad` 与 `prepare_ace_linux.py` 较 1397 零差额，且本轮 `auto-case`/`ace_linux_inputs.py`（`keys_sha256=180bc786...`、`semantic_sha256=2f559ee1...`、`suite_sha256=93906970...`）及 `stdlib.json`（`e66358ac...`）与 1397/1419 逐字节一致、5 套 `ace_linux` 单测与 V-03 CLI 拒收全部通过，用户裁定 **T-03 复用 `1397`/`1418` 活体实跑收据**，T-03 闭合（`current_step: 3/8`）。
- **裁定 A2（`Cargo.lock` 只读边界）**：保持 PLAN-1420 只读边界，不修改 `Cargo.lock`；`4eac70aa57` 漏同步 `a2r-std` `chrono` 依赖交责任方另案同步。
- **裁定 A1（暂停等待 Spark）**：暂停本案等待 Spark 交付并推送 `PLAN-1445`（`drafting 0/8`）与 `OS-112`（`drafting 0/8`）；保持 `status: executing`，保留专树 `D:/autostack/.wt/lang-1420/`（基面 `e20293713e`）与已登记材料区 `D:/autostack/plan-artifacts/plan-1420/auto-lang/r01/` 待续跑 `T-04`～`T-08`（续跑时并核 `e20293713e` 之后主线新合入如 `ad2e9837b4` 的增量）。

### 2026-12-24 · stage: work · PLAN-1420 r4 · 收件完成（PLAN-1445 / OS-112）、跨仓 rebase 与 T-04/T-05 闭合

- **跨仓同步与专树修复**：
  - `auto-lang` 专树 `D:/autostack/.wt/lang-1420/auto-lang`（`plan-1420-dev`）快进至 `e5ae770c9c`（含 `PLAN-1445` 四条代码提交与归档、`PLAN-1440` 文档）；主检出 `17a1c2a43d`（仅簿记提交）。
  - `auto-ui` 基于 `origin/master@ec3e7987d` 重放：原本地 `PLAN-288` 重编号为 `PLAN-289`（`8bf3b3128`，`.next-id` = `290`，Spark `PLAN-288` 保持原样），`PLAN-035` 重放为 `8155f168a`；另开兄弟 worktree 修复 Spark `a33d8c21b` 遗留的 `av_backend/host.rs` Windows `ShellExecuteW` 编译阻断（`windows_sys` → `windows = "0.58"`，提交 `e24eec1c9`，`--features ace-bridge` 编译零错、`host.rs` 零警告，`plan136_gap_tags_tests` 7/7、`open_default` 单测 1/1，5 专树均 `wt-guard: clean` 后移除）。
  - `auto-os` rebase 到 `origin/main@bed56a4`（`PLAN-113` 更新为 `f57d9ea` 引用 `PLAN-289`/`8bf3b3128`，`os-desktop -- ace_host::tests` 11/11 PASS）；`auto-explorer` rebase 到 `origin/main@0afd1d5`（`24dbefd`，双侧保留 `PLAN-1445` 与 `PLAN-016`，WIP 完整恢复）；`auto-scape` 通过 worktree 更新两处 `PLAN-289` 文档引用（`d2b3236`，`wt-guard: clean`）。
- **四环境联合核验摘要（T-04 `[x]`，V-02/V-04）**：

| 环境 | 基线 / 来源 | 核验结果与覆盖 | 未闭项 / 限制 |
|---|---|---|---|
| **Windows x64 MSVC** | `auto-lang@e5ae770c9c`、`auto-ui@e24eec1c9`、`auto-os@f57d9ea`、`auto-explorer@24dbefd` | W4 归档 8/8（221 通过 / 53 批准不适用）；`1419` 后与 `PLAN-1445` Win 增量组实跑通过（`auto-test-cases`+`case-pilot` 44/44、`auto-terminal-core` 8/8、`auto-host-runtime` 143/143、`ace-av` 74/74、`plan1445_legacy_interval_tick` 1/1）；`auto-ui` `ace-bridge` 编译修复；`V-05` `ace-syntax` 回退演练通过 | `Cargo.lock` 漂移（`4eac70aa57` 漏 `a2r-std` `chrono`；本案保持只读，交责任方另案同步）；`fixed-tests.py` 因运行期 `cargo` 自动重写锁致 `gate_passed=false`（已还原锁至 `5808A67E...`） |
| **Aunix x86-64** | `1397`/`1418` 活体收据 + `OS-102 r14` + `d06-r05` | T-03 依用户裁定 A3 复用（输入/标准库摘要逐字节一致，5 套 Python 45/46 + V-03 4/4）；`check_d06_candidate.py` `rc=0`（22 项 D04 回退完整，`apps: 6`） | 沿用 `1419` M3 既有条件项 |
| **Spark Linux/ARM64** | `PLAN-1445`（`archived`，`pass` 0/8）+ `OS-112`（`archived`，`pass` 0/5） | 窗口矩阵 **20/20 PASS**；`auto-term` 3/3×13 `已验` + 侧车 5/5 PASS；`027-file-manager` `a2r-rq-open` 6/6 连续 PASS；`015-notes` 中文保存/拒写/重开 PASS；`D-BATCH-1419-AAC-ROADMAP-PIN` **CLOSED**（`AD89A6904D953C7A`） | 2 项跨仓回归：`028-launcher` AV（OS-105 行 72/75，`app.at:1861 process.spawn`）、`os-config` A2R（行 143/145，`SD-03` 拒收 `AUTOTERM_ENGINE_DLL`，密封去覆盖变量正例已通） |
| **KVM/QEMU Aunix/ARM64（S5b-K）** | `OS-112` `plan-112-s5bk-matrix.json`（`reconcile_s5bk.py rc=0`） | **20 格 = 10 A2R `pass` + 10 AV `excluded`**（0 fail/blocked/unverified）；6/6 应用 RQ 采纳/重连；闭环 OS-111 缺口 #3（`os-config` 页面内 PTY）；V-05 坏件拒绝恢复全 PASS；5 轮基盘 SHA 不变 | 2 项来宾交互注记（`015-notes` 480×320 `+` 裁切、`027-file-manager` MCP 行未触发 `xdg-open`；业务已由 Linux 端实证） |

- **OS-105 / 单元与交接键核对**：`146 = 48 已验 + 9 首发 [64, 66, 70, 75, 77, 79, 141, 143, 145] + 89 M8 后延期（82 未验 / 6 失败 / 1 阻塞，零重叠）`；45 单元中 `44/45` 已归档（仅本案在途），57 跟踪文件中 `56/57` 已归档；`V-04` 9/9 反控全过。四交接键：`1413-W` / `S5b-W` / `S5b-A` / `S5b-K` 均完成核验（`S5b-K` 附上述披露限制）。
- **M4～M13 采用与成本表（T-05 `[x]`，V-05/V-06）**：`m35_group_audit.py` 在 `e5ae770c9c` 复核 174 组（`config_sha256=2f9da792...`、`toolchains_sha256=1ff16dd1...`，与 T-01 完全一致）。依 [1408](../reports/plan-1408.md) / [1409](../reports/plan-1409.md) 与 D7 原则：

| 场景（`PLAN-1409` 5 类） | 采用结论 | 依据与回退 |
|---|---|---|
| 日常语法/语义/源层回归 | **沿用原入口**（Win `cargo t`） | 缺同版权重不报总体迁移比例；原入口完好 |
| 双宿主制备与 Aunix x86-64 对照 | **沿用原入口**（保留双端核验） | 1397/1418 活体与本轮摘要对账一致 |
| AV / A2R Windows 原生与桌面 UI | **沿用原入口**（Win x64 MSVC） | Spark 无 Win64 PE/COFF/WebView2；`auto-ui` `host.rs` 已修 |
| Linux ARM64 真窗 / RQ / 侧车密封 | **Spark 主办，保留对端验证** | S5b 20/20 与 S5b-K 10/10 已实证，Win 排除 Linux/WSL |
| 整仓里程碑批次（`cargo t all`） | **沿用原入口**（Win 主检出单实例） | Spark 缺完整 GTK 栈（`PLAN-1440`）；本案 `T-07` 待裁定执行 |

- **本轮 Windows `PLAN-1445` 增量实测耗时表**（无新增仓内用例；`ace-core` 过滤器 `source::cst::project` 命中 0/187，单列未宣称覆盖）：

| 检查范围 / 模块 | 结果与数量（执行/排除） | 准备/构建 | 测试 | 总墙钟 | 备注 |
|---|---|---:|---:|---:|---|
| `audit_t04_posthandoff.py`（含 V-04 9/9） | PASS（12 仓+`auto-scape`、1445/112、V-04） | 无 | `0.823s` | `0.823s` | — |
| `m35_group_audit.py`（`groups-post1445.json`） | PASS（174 组，SHA 同 T-01） | 无 | — | ~`13s` | `rc=0` |
| `audit_t05_posthandoff.py`（含 V-05/06） | PASS（`needs_scope_ruling_or_conditional`） | 无 | `0.018s` | `0.018s` | 3 项显式挂起 |
| `auto-test-cases` + `case-pilot` | **PASS（44/44，6 排除）** | 含在 `fixed-tests` | `37.666s` | 含在 `51.857s` | 含 `aac_baseline` 全绿 + 新反控 |
| `auto-terminal-core` | **PASS（8/8，0 排除）** | 含在 `fixed-tests` | `2.650s` | 含在 `51.857s` | — |
| `auto-host-runtime` | **PASS（143/143，0 排除）** | 含在 `fixed-tests` | `11.049s` | 含在 `51.857s` | — |
| `fixed-tests.py` 外层门控 | `rc=1`（`gate_passed=false`） | — | — | `51.857s` | `cargo` 重写漂移的 `Cargo.lock`（`5808A67E→422E0F51`）；已还原 |
| `ace-av --lib -- plan1445_legacy_interval_tick` | **PASS（1/1，73 跳过）** | ~`77.5s` | `0.140s` | `77.691s` | `rc=0` |
| `ace-av --lib` | **PASS（74/74，0 排除）** | `0.34s` | `1.680s` | `2.024s` | `rc=0` |
| `ace-core --lib -- source::cst::project` | 命中 0 / 187（不充 PASS） | ~`114s` | `0.000s` | `114.042s` | 过滤器无匹配 |

- **本轮新增收据 SHA-256（`plan-artifacts/plan-1420/auto-lang/r01/`）**：`t04/posthandoff.json` `528ef0a9c270cf27de84e960daeb5be9d26e36638cff68de4d4d7a7712539ca1`、`t04/v04-posthandoff.json` `8fd6f8f765fc797a8c0941323899af3b9833894bf28e058eff3d89e85c2064be`、`t04/win-delta-1445/fixed/results.json` `483099b9c709b1448c496f5df413db0307887b95c36f67d64b404b3b670ec317`、`t05/groups-post1445.json` `cb657a425ef9c61ddb7be49d0855482fa972583bc5ad1f4d1c62d778663ec995`、`t05/audit-t05-posthandoff.json` `4580cd33d9ca2ff1282fd3170569483daae461c0d00bb77b3c0294061d4760e0`。
- **进入 `T-06` 复审 / `T-07` `cargo t all` 前需裁定项**：`audit-t05-posthandoff.json` 实态判为 `needs_scope_ruling_or_conditional`——3 项挂起：① `028-launcher` AV（OS-105 行 72/75）；② `os-config` A2R（行 143/145，`SD-03` 集成）；③ `auto-lang` `Cargo.lock` 漂移（`4eac70aa57`）。另注 `Config-020`（`execution_done 6/6` 未归档）与 `auto-os-distro` 未推送 `936e5b7b3d`。

### 2026-12-24 · stage: review · PLAN-1420 r4 · outcome: pass · next: T-07 cargo t all & T-08 merge

- **用户两项裁定落地**：① 独立 L0 工作树 `fix-cargo-lock-a2r-std-chrono` 已补齐 `Cargo.lock` 缺失的 `a2r-std` `chrono` 条目并快进合入 `master@9fbe2dd587`（SHA-256 `422E0F5160C7604A7C695DB3FA8648177F5D2FF8BB298324B8680265391ED31E`，`wt-guard: clean`，已清理）；`lang-1420` 专树已同步至 `9fbe2dd587`（同时纳入 `a8639af194` `PLAN-035` 宿主 ops，交 `T-07` 覆盖）。② 批准按 M3 `PLAN-1419` 先例执行 **M3.5 S5d 有条件联合签收**，将 `OS-112` 两项跨仓回归具名记入 `KNOWN-DEBT-AND-RISKS.md` 与交付报告，立即推进 `T-06`～`T-08`。
- **独立终审（`T-06` `[x]`）**：独立只读 `research` 子代理（`df031a4c-40b0-4476-9325-b9bceed8e893`）给出 **`pass`**（0 阻断 / 7 非阻断备注），全部 15 份 `r01` 收据 SHA-256 与 §9 逐字节核对一致，详见 [plan-1420.md](../../reviews/plan-1420.md)。无 SD 项、无代码改动、无 `.autoos/specs.json` 写入。

### 2026-12-24 · stage: merge (T-07 / T-08) · PLAN-1420 r4 · checkpoint: archived

- **`T-07` 主检出单实例 `cargo t all`（`[x]`）**：`master@e12e4d24b8`（代码等同 `9fbe2dd587`，`NEXTEST_TEST_THREADS=4`，`Cargo.lock` `422e0f51...` 零变化，`source_state == prepared_source_state = 2c61f19f...`）：`--prepare-only` exit `0`（`489.035s`，`prepared.json` SHA `44bf2eb8015fc5f62aaa22b056717485d314fcde0a4c1e451df7e4e3027f56ec`）；`--run-prepared` exit `1`（驱动 `164.717s`，总 `165.575s`，`results.json` SHA `5aa1800f0bd520d1c951af807fe5f0f85509cfefa373e127c8a2d0bf7073e107`，`gate_passed: false`）。结果 **34/35 PASS，1 FAIL**（执行 `1,681` 项，排除 `15` 项）：`D-BATCH-1419-AAC-ROADMAP-PIN` 已闭环（`auto-test-cases, case-pilot` **44/44 PASS**）；唯一红项 `auto-generation-core`（62/63）`shared_generation::backend_diagnostic_tests::web_legacy_text_uses_end_or_length_and_preserves_log_calls` 源自 `4eac70aa57` 标量 `substr` 发射变更，登记为 `D-BATCH-1420-WEB-SUBSTR-TEST`。台账 `.last-batch-regression.json` 已保留 `1419` 历史于 `previous`。
- **`T-08` 联合交付与归档（`[x]`）**：发布 [plan-1420.md](../../reports/plan-1420.md)，登记 `D-M35-OS112-LAUNCHER-AV`（行 72/75）、`D-M35-OS112-CONFIG-A2R-SD03`（行 143/145）、`D-BATCH-1420-WEB-SUBSTR-TEST`，更新 [v06-m35-delivery-roadmap.md](../../design/strategy/v06-m35-delivery-roadmap.md) 与 [roadmap-v0.6.md](../../roadmap-v0.6.md)，`git mv` 归档至 `docs/plans/archive/1420-m35-joint-milestone-signoff.md`（`status: archived`）。无 SD 项、无阶段标签、无 `.autoos/specs.json` 写入。
- **`checkpoint: cleaned`（2026-12-24）**：交付提交 `081e1a573ba2dd71245cff03ed11d5d9d0d93b0a`，清理前归档 SHA-256 `be22093c5ddff16f44d07e753ee19722720489cc47a19e19778dd1b2de03cf74`；`D:/autostack/.wt/lang-1420/{auto-lang,auto-down}` 均通过 `wt-guard: clean` 并移除，分支 `plan-1420-dev` 与空组目录已删；`D:/autostack/plan-artifacts/plan-1420/` 已全量删除（`545` 文件、`446,820,761` 字节，`holds: []`），`.retention/policy.json` 已登记 `merge_closeouts` 并移出在途清单。

## 10. 待澄清事项

执行授权由用户决定。各仓负责人在 T-01 提供候选及上次有效基点。W4、S5b 和 Linux 负责人分别交正式签收、完整产品差额及同版证据。无法证明适用性或恢复能力时，由源仓补证或提交范围裁定，相关项保持未签。
