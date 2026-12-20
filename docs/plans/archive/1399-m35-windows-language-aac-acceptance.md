---
plan_id: PLAN-1399
status: archived
feature_name: M3.5 W1 · 语言、AV/A2R、标准库与 AAC 可移植路径的 Windows 验收
author: [Codex]
created_at: 2026-12-19
updated_at: 2026-12-21
plan_revision: 3
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-a2r, auto-ac]
current_step: 8
total_steps: 8
---

# [PLAN-1399] M3.5 W1 · 语言、AV/A2R、标准库与 AAC 可移植路径的 Windows 验收

## 0. 变更摘要

**Windows 主办。** 先接已归档 1394 的 `1394-r02`，再接 1395 以及本期实际合入的共享语义和工具变更。可与 W2、W3 及 W4 的范围准备并行。不要求 Spark 在线，也不能要求原案重新打开来收回执。

**M3.5-W 分工。** 本案只签语言、AAC、标准库及工具。按 1401 T-03 的同一批仓库提交、锁与输入领取，按来源键保留覆盖关系，共用组只计一次。准备与其他两组并行，冻结后在 Windows 本地集中补差，除高风险样本外无需逐案取件。目标故障在本端定位，公共故障交 Spark。修复换版后重验受影响项。独立于 OS-102，不能以 Weston、KVM 或来宾结果代签。

## 1. 目标

在 Windows x64 MSVC 上确认 Spark 主办的变更没有破坏既有语言、标准库、AV/A2R、AAC 可移植与回归工具入口。验证范围由实际变更和消费者决定。原生驱动、Win64 ABI 和 PE 归 W2，界面动作归 W3。

## 2. 架构方案

| 来源 | W1 负责 | 边界 |
|---|---|---|
| D0、D1、D2 与工具基础 | 核输入、分组、语料选择、语义和降层，追到真实 AV/A2R 输出 | D0 旧样本不代表 D2。D6 只能处理已允许的组 |
| D3 与后续 AAC | 支撑包、前端、增量、真实 Auto 源及原 Windows 测试 | 预制、Host/Bridge、Gen1 涉及原生时与 W2 分工，保留原认证 |
| S1、S4d、平台共享改动 | 受影响的 Windows 语言和标准库、准备工具的本地兼容性 | 1397 比较两份制备包仍归原案，W1 不执行 Aunix 测试或替代 VM 对账 |

## 3. 技术栈

Windows PowerShell 7、Rust MSVC、Cargo、nextest、Python 与既有固定组入口。按 [固定组规范](../specs/auto-test-case/fixed-regression-baseline-and-ownership.md) 先核实际 target 和分组选择，再按原流程准备并执行。同一冻结版本的相同组与 W2 协调一次运行。

## 4. 需求分析与背景调查

依据 [v0.6 总路线](../roadmap-v0.6.md#v06-m35)、[Design 83](../design/83-spark-native-linux-and-arm64.md#windows-acceptance)、[本期分派](../design/strategy/v06-m35-delivery-roadmap.md#w1) 和[交接指南 §9](../guides/m35-spark-execution.md#w-handoff)。2026-12-19 用户批准 W 线，Spark 对已交付的 Linux 范围独立归档。以各仓已采用版本、交接记录和实际消费者确定本案范围。

- D2 已在 Spark 归档。取采用提交 `6f30838737f03971938edf7ac57512409934eb91` 及归档提交 `2a482ac02` 的 `docs/plans/archive/1394-m35-language-spark-development.md` §9。有效历史请求 `1394-r02` 替代 `1394-r01`。原请求输入摘要 `7ec1f4214f56a7463c6592fcce9d60e39eedffbf4f8d6109c15ab0960d06b7bb`，请求摘要 `95135ebf4c4569701b00c615864afe1595a57ce9a1a6d7b467e495b6cf6a3e3c`。历史预期为 ace-syntax 180、ace-semantics 308、ace-lowering 12，实跑前均待验。
- [1395](../design/strategy/v06-m35-delivery-roadmap.md#d3) 在 Spark 已归档（`47dd36408`），交付提交 `fc36279d1891262357fb7e725cd5a4ab714c4192`。先从 `docs/plans/archive/1395-m35-aac-portable-development.md` §9 核原请求 `1395-r01` 是否被替代、三项 Windows 路径条件排除及全部未验项。该案记录新增的可移植用例、七组分类和增量恢复。`ace-aac-frontend` 在本期较早检出可能不存在，核实际采用版本和真实 target 后再引用。不要用另一端较新的产物补齐本地缺口。
- [1393](archive/1393-m35-fixed-group-platform-audit.md) 为分组审计，[1396](archive/1396-m35-windows-targeted-regression.md) 为定向工具。[配置](../../scripts/test-groups.toml)与[执行器](../../scripts/fixed-tests.py)是实际入口。Windows 侧只对 D6 已核准的单组使用该工具，其他职责由 W1 本地直接执行。

## 5. 详细设计

### 5.1 开工与记录

Windows x64 MSVC 主办。先在主检出核本案修订与在用树，在 `D:/autostack/.wt/lang-1399/auto-lang` 使用唯一 `plan-1399-dev` 分支。冻结候选只读验证，跨仓按同组真实检出、锁定提交和批准的依赖根解析，不能以链接替代。开工登记 `D:/autostack/plan-artifacts/plan-1399/auto-lang/<round>/`。下文 `$P` 是该轮已登记的绝对目录，每次执行用新子目录。原始结果、变异副本、截图和日志不得入库。每次变更后在主检出 §9 留必要摘要、命令、可重建输入与下一步，不能仅留将被清理的路径。

### 5.2 选择与复用

1. 读取 W4 的仓清单，同时从每仓已合入提交反查未登记改动。先核 1394-r02 是否已有匹配的 Windows 结果。若没有，按原请求和原修订重建，在隔离验证树做三组实跑。找不到原件时核归档中可重建的规范字节与逐例集合，仍无法匹配则以新 ID 建立替代请求，保留旧请求未签原因和完整同义性审查，不伪造旧回执。
2. 原请求和本期最终候选分两行。对每组比较测试身份、语料完整性、选择配置、源和锁、相关消费者与工具版本。数量相同但用例集合不同必须逐键解释，不能把 180/308/12 固化成后续所有版本的阈值。只在身份等价时复用。D0 的 175 项和 D1 的静态清单不能直接冲销 1394-r02。
3. D3 先列 `ace-aac`、`ace-aac-syntax`、`ace-aac-incremental`、`ace-aac-host`、`ace-aac-bridge`、`ace-aac-gen1` 和 `case-aac-gen1-language-parity` 的实际平台、目标与预制条件。额外核新增可移植组。把需原生驱动或 PE 的检查分给 W2，双方共同登记消费点。W1 验早期真实语料、前端成功与诊断、缓存有效重用、改输入失效、复原后重开。只对支持范围判定。
4. 共享语义/标准库改动从源 Case 和原始预期追到实际运行，核输出、错误阶段、退出和资源。按触面选择 `ace-av`、`ace-a2x`、`case-av-language-parity`、`infra-fixed` 等。若涉及 native 请求、AC 合同或缓存，交 W2。若是 UI 消费差异，交 W3 真实窗口动作。
5. 逐项列发现、执行、忽略、批准的平台排除、未执行、内部失败、首次红和重放。分开记录准备、发现、执行和清理时间。保留旧失败责任，组不存在、无法准备或零执行不计通过。不可为了通过调整预期、预算或跳过条件。

### 规范增量

本案验证现有承诺，计划不改产品、公开接口或既有规范。本期检查和判定写入 §9，复审核实无合同变化时 SD 为空。若发现产品问题，保留失败并交责任仓处理，修复按采用版本回验。归档只更新 W 路线的结论、证据位置和未签边界。

## 6. 测试设计

以下为拟执行检查。示例使用 PowerShell 7。先核位置、采用版本与工具，失败保留退出码和首个差异，不执行来自清单的任意命令。Windows 不运行 Linux/WSL。

以下从已核的 Windows 专树执行。先检查没有误用其他 target 或 stale prepared。`$P` 的各子目录均须是本轮新目录。示例对应 1394-r02 的组集合。若原始请求需拆分，分别选择和保留映射。

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
git rev-parse HEAD
git status --short
rustc -vV
Get-FileHash -Algorithm SHA256 -LiteralPath Cargo.lock,scripts/test-groups.toml
python -B scripts/fixed-tests.py ace-syntax ace-semantics ace-lowering --select-only
cargo t ace-syntax ace-semantics ace-lowering --prepare-only --out "$P/lang-prep"
cargo t ace-syntax ace-semantics ace-lowering --run-prepared "$P/lang-prep/prepared.json" --out "$P/lang-run"
Get-FileHash -Algorithm SHA256 -LiteralPath "$P/lang-run/results.json"
```

准备失败时先记录命令、阶段、退出与剩余磁盘，不能直接运行旧 prepared。核 `results.json` 的实际逐例结果、内部 gate 和三组归属。对适用 AAC 组选用下列命令做静态预检，随后以核准的实际组跑 `cargo t <组名> --out <新目录>`。带平台预制的组按原说明先做同版准备。

```powershell
python -B scripts/fixed-tests.py ace-aac ace-aac-syntax ace-aac-incremental --select-only
python -B scripts/fixed-tests.py ace-aac-host ace-aac-bridge ace-aac-gen1 case-aac-gen1-language-parity --select-only
cargo t ace-aac --out "$P/support"
cargo t ace-aac-incremental --out "$P/inc"
```

仅在 D3 已采用且组存在时再跑 `cargo t ace-aac-frontend`。若当前候选已有正式替代入口，记录映射和同一用例实际执行结果。

| ID | 输入与执行 | 独立预期或反控 |
|---|---|---|
| V-01 | D2 请求链 | r02 版本、输入与摘要匹配。r01、错仓、改组或同数量换名均不能签 r02 |
| V-02 | 三组原始结果 | 核实际选择和执行集合。只选中、零运行、父 exit 0 但内部失败的副本一律拒绝 |
| V-03 | 语义及标准库真实消费 | 正例与受检负例都到达声明阶段，核 AV/A2R 的值和失败分类。单独 parser 通过不替代消费者 |
| V-04 | AAC 前端与支撑包 | 真实 Auto 模块、非法输入与引用预期均可追。只验证 Rust 参考或 Windows 条件空集不得签收 |
| V-05 | 增量与恢复 | 同一输入重开、变更一项再恢复，核真实失效与干净构建的结果，不能仅依据耗时推断命中 |
| V-06 | 最终复用与差额 | 对真实候选列新增、删除和平台差异。在副本改变锁或预期，旧证据需失效，其他 W 线能按引用核对 |

### 集中验收交接

W4 给出冻结候选后，以 1413 的源码、锁和 Windows 工具清单执行 cargo t ace-a2x auto-generation-core a2r-std auto-host-runtime 及实际增量。与 1410 已验 718/718 逐例比身份，不直接继承结论。将命令、分母、失败分类和重放交 W4。

| 移交键 | 来源 | 验证范围（按上文分工执行） |
|---|---|---|
| 1413-W | [PLAN-1413 · 后端](1413-m35-spark-a2r-app-backend-stdlib.md) | 在 Windows/MSVC 按 1413 V-04 复跑四组及受影响增量，逐例核 66 个 MSVC、/STACK:268435456、32 个 Node 依赖、worker 空 stderr 与 HTTP 截止。W1 主测，W2 核工具、链接和 ABI 差异，保留首败与重放。 |

记录来源提交、工具和包、系统/架构、预期、实际、失败重放及负责人。移交时状态为待核，已有同版证据核实后可复用。原始分母、排除依据和未执行项单列。缺件、零执行、其他架构通过均不能抵扣。

## 7. 验收标准

| ID | 阶段 | 关闭条件 |
|---|---|---|
| AC-01 | work | V-01、02 覆盖 1394-r02 的实跑或有明确映射的等价重验，来源和差额可复算。 |
| AC-02 | work | V-03 受影响共享语言、标准库和实际消费者结果齐全。 |
| AC-03 | work | V-04、05 可移植 AAC 与原 Windows 支撑链闭合，原生项已交 W2 具名接收。 |
| AC-04 | work | V-06 候选下逐项有真实结果或获准的排除，W1 无未闭失败，已交 W4。核 §6 集中验收交接项及其适用范围。 |
| AC-05 | review | 独立复审全部工作条件，核原件、覆盖、反控、失败与重放，排除同数换项、假通过及过期证据。 |
| AC-06 | merge | 冻结采用版本的必要并集已验，结论和未覆盖边界已交 [W4 · 1401](1401-m35-windows-milestone-signoff.md)，复核变更及回退依据，完成归档和本案清理。 |

**集中验收通过条件**　上述本案适用项逐项有可复算的同版通过证据或明确范围裁定。首败需具名修复和重验。独立复审确认无漏项后方可归档或签收。

## 8. 执行步骤

- [x] T-01 · work · 从 1394-r02、1395 和主线差异提取 W1 检查，先和 W2 确认共享组。V-01，AC-01。
- [x] T-02 · work · 接 T-01，核 D0 身份、D1 组定义、D6 适用范围，重建原请求并验错件。V-01、02，AC-01。
- [x] T-03 · work · 接 T-02，按 §6 验语言三组与同版消费者，保留首次结果并独立核内部结果。V-02、03，AC-01、02。
- [x] T-04 · work · 接 T-01，可独立准备。核 AAC 七组和新增 target，跑支撑、前端、真实 AV 与增量恢复。V-04、05，AC-03。
- [x] T-05 · work · 接 T-03、04，补实际共享变更和标准库消费者，登记 Windows 专属与 W2/W3 接手证据。V-03、06，AC-02、04。
- [x] T-06 · work · 接 T-05 和 W4 最终候选，复核身份、重验差额和修复，交本期结果表及回退说明。V-06，AC-04。 同时交 M3.5-W 的来源键、复用依据和未闭项。同步核本案集中验收交接项。
- [x] T-07 · review · 接所有 work 项。独立复核 AC-01～04、V-01～06，抽查一次真实原始结果和一项变异拒绝，核来源、遗漏、警告及规范影响。记录提交和结论。AC-05。
- [x] T-08 · merge · 接独立复审通过。核冻结后差额并重跑受影响项，写 §9、更新路线和归档链接，登记接收范围。按本仓守卫核本案材料与工作树清理，未闭项不得冒签。AC-06。

## 9. 复审记录

### 修订前记录（以下旧排期按本节末尾的修订执行）

2026-12-19 · stage: new · PLAN-1399 r1 · outcome: pass · next: work（T-01）。用户已批准 M3.5 Windows 集中验收，依据 Design 83 §1.1.1 与联合路线 r13。只做过立项静态核查，所有平台实跑与签收均待执行。

首批待核来源为 1394-r02、1395 及前期共享组。每条登记检查键、来源与最终提交、用例集合、命令、计数、内部结果、首败、重放、排除、复用依据和 W4 引用。

2026-12-19 · stage: new · PLAN-1399 r2 · outcome: pass · next: work / T-01。按用户批准的 M3.5 路线 r16 修订。本期 Windows 迁移案内分工负责语言、AAC、标准库及工具。 保留原状态、已验范围与历史记录。此处只评审计划，不计产品实测。

### 2026-12-19 · work · r2 · Windows 早验

用户要求在 Windows 继续推进，保留 1397 的独立执行。唯一实施树见 §5.1，分支 `plan-1399-dev`，材料轮 `r01`，组内 auto-down 固定 `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`。先按原请求检出 1394-r02 的 6f30838737，再按祖先链快进到 1395-r01 的 2284aa151f，最终候选另验。W4 预查点 `9b8f5026f500e4327281b604b7217e746f0b25af` 尚未冻结。Windows x86_64-pc-windows-msvc，rustc 1.98.0 (88d9e12ae)，Cargo 1.98.0，nextest 0.9.138，Python 3.14.2。

T-01 · 对两份原始请求与预查点分别执行 `git diff --stat <rev> 9b8f5026f5 -- ':!docs'`，差 38 / 28 文件。W1 领取 D2 三组及 AV、A2R 真例，D3 的 ace-aac、ace-aac-frontend、ace-aac-incremental 与 infra 的路径和选组检查。新 lexer、grammar、增量恢复、A2R 调度、Case 预期和执行工具均需核差。W2 已接收 ace-aac-syntax 的 1046/1047/适用 CT、Host、Bridge、1053 Gen1、case-aac-gen1-language-parity 及变更的 Native、foreign_exec。共同的 AV 结果按用例去重、保留消费点，原生预制不可从早期工作树搬用。W3a 领取界面。Windows 不执行 Linux/WSL 用例。

#### T-02 · 两份历史请求的独立重建

W4 stage02 的 W1 表共 27 键，另有 W2 的 18 键。核 [D0](archive/1392-m35-spark-first-development-handoff.md) 原 1392-r01 仅 175 项，未含 grammar overlay 五项。[D1](archive/1393-m35-fixed-group-platform-audit.md) 的组数按 `git show <rev>:scripts/test-groups.toml` 解 TOML 复算（0.096s）。D2 有 173 个原生组，nextest / case / python 为 80 / 82 / 11。D3、预查点、后到 a2edf5ab2e 均为 174，只增 ace-aac-frontend，原七项 AAC 仍在。D6 原 180 项仅 ace-syntax 单组及旧配置，多组和新组表均走原生固定入口。

按交接指南 §8.3 取 `git ls-tree -rz <rev>`、`git cat-file --batch` 原字节，POSIX 路径升序，清单和请求均为 UTF-8、sort_keys、indent=2、末尾 LF。1394 取归档 §9 的 9 文件和 9 目录，先核 r01 原件 5a65f8af…3546b，再仅改 request_id、revision、inputs_sha256。1395 取归档原 JSON 与全部非 docs blob，按请求绑定实施版，未以合入 SHA 替换。以下四个摘要均与独立历史记录逐字节相符。

| 请求和实际提交 | 文件 / 字节 | inputs_sha256 | request_sha256 | 复算与拒绝 |
|---|---:|---|---|---|
| 1394-r02 · `6f30838737f03971938edf7ac57512409934eb91` | 148 / 3,473,696 | `7ec1f4214f56a7463c6592fcce9d60e39eedffbf4f8d6109c15ab0960d06b7bb` | `95135ebf4c4569701b00c615864afe1595a57ce9a1a6d7b467e495b6cf6a3e3c` | 0.3103s，错仓、改组、错目标、旧 r01、改锁 5/5 拒绝 |
| 1395-r01 · `2284aa151f650f95003e68260144d2528ccea3d4` | 8,466 / 167,225,951 | `850dc97a5c0e8accb9843c9ddb01d22a75f22c22db0badc3a149d605bf1f6c4c` | `249aa1916518d4a93e7ac7ef11d84ccaf2654749d60c9ee8572ab630a1cd8fc8` | 1.7422s，错仓、改组、错目标、改锁 4/4 拒绝 |

重建合计 2.053s，原件在本轮各请求名下。T-02 只验请求，逐例终态与假通过副本归 T-03、04。实测以各自提交、同一 Cargo.lock `f5eecabe5c8764389f3123f00075d90bfb179ea9ad05818eb841aaf3ba2024c1` 和各自组表为准，不能按数量吸收旧回执。

**D1 交叉核对。** 在 D2 与 9b8f5026f5 的 W2 专树分别执行 `python -B scripts/m35_group_audit.py --out <新文件>`，再用同工具 `--diff <D2> <W2> --out <新文件>`。耗时 9.837、9.802、0.105s，均 exit 0。两版分母、组表及 all、default、set:ace 展开均与原入口一致，173 组未变，新增 1 组，未删除，工具/平台/定义差异均 0。ace-semantics 混合组中 Windows 专有的 sema_boundary_split_route_hotspots_untouched 依赖 5666c123..b76eca8d，本地两提交可解析、祖先关系成立、差异 72 文件，实际运行另核。静态工具不执行产品测试。

W4 增量 02 又交 `1397-W1-AV`，当前 28 键。原超时与 2624/2624 同预制重放见 [W4](1401-m35-windows-milestone-signoff.md) §9，仅作历史证据。D2 和 D3 原始提交与预期均不改。

#### T-03 · 1394-r02 的 Windows 回执

从 20:33:39 到 21:12:54，全机轮询未发现可启动窗口，历时约 2,355s，含并行静态准备。先后有其他专树的 Native/AV、auto-ape、parser-015/017、auto-musk 以及 lang-017 的三组准备及执行。空闲后在 6f30838737 干净专树按 §6 依次执行 `--select-only`、`cargo t ace-syntax ace-semantics ace-lowering --prepare-only` 与 `--run-prepared`，目录为本轮 `1394-r02/{prep,run}`，均 exit 0。另一个 autoparser-frontend 命令在本轮启动后并行进入，以下不作独占性能基线。

| 组 | nextest 总数 / 选择 / 通过 / 原过滤 | 归档构建 | 发现 | 运行含解包 | invocation |
|---|---:|---:|---:|---:|---:|
| ace-syntax | 183 / 180 / 180 / 3 | 68.008s | 0.954s | 3.012s | 3.980s |
| ace-semantics | 318 / 308 / 308 / 10 | 10.255s | 2.496s | 4.868s | 7.377s |
| ace-lowering | 12 / 12 / 12 / 0 | 67.994s | 0.529s | 0.567s | 1.116s |

准备外层 149.419s，运行外层 13.110s，合计 162.529s，清理含在调用内未单计。nextest 的 13 个原过滤不进入请求分母。500 个选择项均有唯一 ok，组内 skipped、not_run、failed、excluded 均 0，list/run 及子进程校验全通过，含历史 796 的 Windows 专项。保留原版本的 ace-core、ace-source-query、ace-av-core、ace-lowering 编译告警，不改源。三个逐键集合的 SHA-256 依次为 `7864038e6ad116505412e3b2c4c22b55707b3bae67e334f9c4ce351c559fe9d7`、`cfdfd8ccaa2f95a7762887373a9e1d53574f6a8117e073a245db306990753a37`、`55e49020b7652f5def3b4fe1723d5fe6a5c5903472ed22e7bf34d8e06d54fc9f`，与原请求完全相同。

初版离线核对直接比较选择与运行两个 JSON 的 invocations，因准备后结构省略 title、args 等字段而断言失败。按原入口 `plan_from_manifest` 比较运行结构，另核全部原 args、archive 命令、路径和实物摘要。对同数换名、子检失败、丢终态、零执行、改配置、总门失败、旧源、改表达式、改为失败 9 个副本均拒绝，含正例 0.256s。原 `run/results.json` SHA-256 `6d0aba6a1d19ac10057ce1c9ba2198befae11c182292d135f3eb1b5702ac1ef2`，本地 `result.json` 为 `94fe8527eb58aa7f177a105e73fa1bf5276681a6f93fdc357c0ba5e7ad0554cb`。同版 `python -B scripts/m35_group_audit.py --receipt <result.json> --out <新路径>` exit 0，11.501s。显示脚本首次误读字面量 $P，改读实际文件，accepted=1、rejected=0，三个组均 verified_pass。未向外部发送。

#### T-03 · 6f30838737 同版的 AV 和 A2R 消费

21:16:14～21:23:32 等其他树 autoparser 两种 feature 的 nextest 释放。明确的集成准备 `cargo build --locked --offline -p auto-lang --bin auto-case -p ace-av --bin av-worker -p ace-a2x-worker --bin a2x-worker`，dev，76.612s，exit 0。三个 PE 的 SHA-256 前缀依次为 1574a92e09c1d9df、afd71027f61de648、406da4ca034fe061。AC_AV_CASE_WORKER、AC_A2X_HIR_WORKER 指向上述绝对路径。保留原编译告警。制备末期主检出另起组，后续仅串行调用单例，不并发开下个固定组。

从 `crates/auto-lang/test/cases/language/` 下 expressions、imports-globals、evaluation-macros、tasks-actors 的 .case.ad 按下列 ID 原样截取，组装 `autolang.suite/2` 单例，输入和每个结果为不相交的同级目录。分别运行 `auto-case run --suite <suite> --case <ID> --target av|a2r --out <新绝对目录>`。核 report、AV probe 及 A2R 的 main.rs、generated.rs、PE 签名、Machine=8664 和真实重启输出。

| 输入（均加 av.parity. 前缀） | 两端观察 | 本轮唯一调用 |
|---|---|---:|
| 1078.baseline-value | 2+3×4 → 2+3×5，保持旧预期两端均报错，改对预期后通过，恢复原件通过。AV 退出 14/17/17/14，A2R 退出 0、stdout 逐行 value:14 或 value:17 | 8 |
| 1085.multifile-call | lib.at 的 42 改为 43，旧预期两端均失败，改对后通过。删库时 AV 原始 text/source.unsupported、A2R parse/source.unsupported，未产 PE。复原回到 42 | 10 |
| 1365.branch-selected-ct-io-denied | AV 原始 bind 映射为 resolve（ac_av.rs 的 Stage::Resolve），cte.capability/denied、ct_execute=0。A2R 同诊断，无 PE | 2 |
| 1090.owned-capture | AV 退出 42，解码 stdout_b64 得 stays owned 加 LF，未截断。A2R 重启退出 0，依次打印 stays owned 和 value:42，stderr 空 | 2 |

共 22 个有效观察，16 次符合原 oracle 的 PASS、6 次要求 FAIL 的反例，最慢 1.097507s。9 个生成的 PE 均以实际路径复跑。另有 82 个未选目标行，不计执行。按 (编号、步骤、目标) 排序，拼各 report.json 的小写 SHA-256 加 LF 再摘要为 `178a1ebd310569f2c4b6b08f44b0d8a54eaa54ed13f431be36b52e78e05cba5a`。复核 0.003s。未新增仓内用例。

保留验证脚本首差。首轮输出嵌在输入下遭入口拒绝，exit 2（外层 1，0.367s）。移至同级后前 18 项通过，脚本误在原始 AV 回执查规范化 resolve（外层 1，13.908s）。按适配器查 bind，1365 两项通过，1090 又误在父报告查解码后文本（外层 1，1.417s）。仅重放受影响的 1090，验实际 console 捕获和重启，exit 0，1.820s。未改产品或预期。各轮发现与清理时间未拆分，材料按 §5.1 在途保留。

#### T-04 · Windows 盘符路径

在 6f30838737 直接调用 `scripts/test-governance/build_storage.py::foreign_compiler_scope`，该文件与 2284aa151、404d612487 零差异，SHA-256 `b0799d4fde1fa0edfe201b4266a156c8e99b1517b0c9e79534573eadf9cf0218`。取本轮外置目录为 cwd，按原三个 drive_relative 用例检查 1 种盘符相对 target、11 种工具环境变量及 2 种无扩展名 argv。14/14 均在路径判定拒绝，绝对 target 1/1 正确返回，0.049s。仅读路径，不执行构建、回收或 Linux 用例。原组的正式执行另计。

22 份回执复核后原专树干净快进至 2284aa151f。直接用 `python -B scripts/tests/test_fixed_groups.py -v` 选 FixedGroups 下的 test_aac_frontend_selects_only_the_portable_target 和 test_cleanup_rejects_drive_relative_ 的 paths、tool_environment、extensionless_argv 三项。4/4 通过，0 skip，执行 0.125s、外层 0.756s，准备、发现与清理未单计。该检查只覆盖选组和路径规则，不计入 AAC 实跑数。

W4 增量 03 已接收新增两键，当前共 30 键。6a85db0f00 已改 AST、前端与锁，D2、D3 分别保留原请求回执和实际状态。T-05、06 按采用版重新核 Wave 0 的默认与实际启用入口、共享语法/语义、降层和下游。T-03 关闭历史请求，不等同 W1 整体验收。

#### 增量 01、03 · 其他任务已完成的实测，仅作版本对照

只读复查主检出既有 `target/test-groups/run-*/results.json` 和对应 run.stderr（两次盘点 0.008、0.010s）。核 source_state 为提交加空变更列表的摘要，win32，组表 2f9da79214a3ce06，发现与执行均 exit 0，逐组 gate、唯一选择、终态全 ok、child_validation.valid、incomplete=0、errors/not_run 空。下表不累加到本轮执行数，不据此签后续候选。

| 已有版本、结果 SHA-256 | 入口与覆盖 | 同名、排除及计时 |
|---|---|---|
| a2edf5ab2e · `353c8ac2e4718d61dc714c51d8283adc8c9660ac47dfc794e9caf8eb0ae0cd98` | auto-ape 39/39、ace-ape 53/53，含 compiler_dialect_v1_pack_sign_sideload_rollback_gc_and_negatives | 两配置相差 av feature，同名 39 个，不能说有 92 个不同用例。未排除。发现含构建 12.847/155.958s，运行 1.247/4.089s，驱动 174.193s |
| 6a85db0f00 · `34478cb1382e24c33d2444fe1ca9c667ba0ecef06b7256df5959315b6c58effa` | ace-syntax 180/180 原过滤 3，ace-source 1434/1434，默认入口运行 p017 的文件模式与重复声明、退役 tag、外部类型及导入 | 另有 run_exe_60s_deadline_bounds_descendant_pipe_hold 原 ignore 1。发现 0.753/0.475s，运行 2.914/9.591s，驱动 13.821s，单独准备与清理未计。未覆盖其余组和非默认入口 |

**交接 · work · 3/8，下一步 T-04。** 21:27:14～21:46:35 分段轮询全机窗口，约 1,161s（含并行静态核对）。先是主检出 ace-syntax / ace-source 预制与运行，之后有其他 workspace 和 musk-055；末次 PID 2488、20592 的 compare 054 与 agent_core 055 仍有 Rust 子进程。按单实例规则本轮不启动下一批。占用检查的 88 是调度端返回值。1395-r01 的三个产品组均 NOT_RUN，exit_code=null，未产出 prepared 或回执，未留排队进程。

专树仍在 2284aa151f，干净。续做先复查机器及原请求摘要。空闲后在该树按 §6 对 **ace-aac ace-aac-frontend ace-aac-incremental** 同次 prepare-only、run-prepared，使用本轮 1395-r01 下新目录。分别核 28/4/22 的原始键、AV 诊断和恢复、用例内跳过与终态，再按 D1 摄入。不要切到共用前端新版冒充原件。原生预制仍由 W2 接，UI-278 保留已有窗口需求。无新增仓内用例、无产品修改，无复审或签收。

#### T-04 · 1395-r01 的 Windows 回执

2026-12-19 22:01:40 复查时 musk-055 仍忙，22:02:01 起持续轮询 145.32s，22:04:27 空闲。核 §9 T-02 两个原摘要，在 2284aa151f 干净专树取本轮 `$P = r01/1395-r01` 的绝对路径。依次运行 `cargo t ace-aac ace-aac-frontend ace-aac-incremental --prepare-only --out "$P/prep"` 和同三组 `--run-prepared "$P/prep/prepared.json" --out "$P/run"`，均 exit 0。三次 nextest 调度，按全部 Cargo target 与原请求逐键核实。

| 固定组 | 发现 / 执行 / 通过 | 准备 | 发现 | 执行 | 运行调用 | 最慢用例 |
|---|---|---|---|---|---|---|
| ace-aac | 28 / 28 / 28 | 65.533s | 0.628s | 8.010s | 8.654s | 2.3341281s |
| ace-aac-frontend | 4 / 4 / 4 | 34.767s | 0.336s | 6.605s | 6.949s | 6.2391531s |
| ace-aac-incremental | 22 / 22 / 22 | 2.422s | 2.575s | 3.786s | 6.372s | 0.8191864s |

合计 54/54，排除、跳过、未执行和失败均为 0，子项与总门全部通过。外层准备 103.1166849s，运行 22.6316814s（驱动 21.9904s），合计 125.7484s，清理在调用内未单计。组内集合 SHA-256 依次为 `cbf695bfd668e8c7fd81ae03d9fae172157dcd7290254822a5f68c3ef043ba34`、`792657a9da0111fabaeb55daca3060297855622ce8b2c421ad1b7952766bf09a`、`8e6d9a4a9273540d0916431ca93db3acddd5f75606fee6bb82d769fb9bb7ae37`。历史版 core、av、source-query、av-core、a2x-core、a2x-rust、native、lowering 的编译警告保留。

支撑包 atom_data 17、conformance 11。前端 4 项含真实标量 CST、1→12 失效、缺右括号诊断与恢复及截断拒绝。最慢为 `missing_close_reports_span_then_recovers`。增量 conformance / driver / package / query / real_flow / session_restore / store 分别为 2 / 3 / 2 / 5 / 5 / 2 / 3。非法改为 true 后保留原内容，改成 4 仅换 d_b，旧 manifest 与坏 A09 不得误准入，完好重开与冷执行同为 3。

`prepared.json`、`run/results.json`、`result.json` 的 SHA-256 依次为 `293eed722d5185d28946778f852b22292b8342423051131270634e89b75314f5`、`ca27d16ef29dace0681055f19c3e4822030b1ea04d3a84be398189286375f268`、`c606584818d5978caffad5539814a76c76bca6aad58c2c702a881923b84a394c`。独立核 10 个二进制目标 0.0044s，按 T-03 同法验收据并拒绝 9/9 个变异副本 0.2414s。原版 `python -B scripts/m35_group_audit.py --receipt <result.json> --out <新路径>` exit 0，9.949s，accepted=1、rejected=0，三组均 verified_pass。

V-05 同一项目同一存储的独立复验。另等 132.925s，`cargo test --locked --offline -p ace-aac-incremental-conformance --lib --tests --no-run --message-format=json-render-diagnostics` exit 0，Cargo 报 63s。材料区 `aba.rs` SHA-256 `a7a79d3c8a9bc831f54335ab2bcf7acb3bd962d69ee6f9650d2a0b1b67d2b6b0`，仅引用本次 ace_av / ace_av_core。初次 rustc 缺少 windows.0.52.0.lib 搜索路径，exit 1，未运行。等 055 完成 1,206.24s，按同次 Cargo 的 linked_paths 补齐原生依赖，重新链接 0.6565746s，执行 0.1973587s，均 exit 0，首次链接和清理未单计。用 main→a→b，b 返回 3，`warmup_persisted` 后销毁重开，连续 edit 至 4、3，每次销毁后 `restore`。三次与独立 `warmup` 同为 3/4/3，manifest 匹配各 1，准入各 3，更新只装 d_b，a 的 Arc 未换，b 内容版本随复原恢复。此项单列，不增加 54 项分母。

**交接 · work · r2 · 4/8，下一步 T-05。** 1395-r01 可移植范围已验，原生五组见 1400 T-01 接收记录。继续核共享语义、标准库与其他消费者，冻结版按 T-06 核输入和差额。以上均为原请求证据，未签最终版。无新增仓内用例或产品改动。

#### Windows 构建缓存 · 2026-12-20

1402 复验排队期间 D 盘剩余约 4 GiB。仅核本树 `2284aa151f` 独有的 target/debug，核无活动进程和租约、git 无跟踪内容、wt-guard clean。策略拒绝清除增量目录，未删除。改用 NTFS 原生 compact /C，未使用 /EXE。incremental 内 .o、.bc、.bin、.rmeta 共 23323 个文件，压缩前后 7,676,857,006 逻辑字节，文件名与内容逐件校验汇总 SHA-256 `501a24d2b5fcf367146632c4219cbc9d2c228f854acaba6c1b67f2f2809a5db1`。另核 deps 下 .pdb、.rlib、.rmeta 共 1339 个文件，6,507,387,788 逻辑字节，汇总 `db74b81f404e626e67cc7520a20679ee9540d71ee3768c659c7f205e210b24ff`。两批均逐字节不变，耗时 134.15s / 61.07s。未改源或验收材料，原有可执行件保留。

#### 2026-12-20 · 接 W4 增量 04

[1401 的预查表](1401-m35-windows-milestone-signoff.md) 保留本线 30 键，增加 018 的语法、诊断和语义缓存两键。当前 32 键。1395-r01 的 54 项仍属于原版，不能代签新语法。1390 要求的 ace-av 由 W2 和 W1 核实际同版身份，共用时只计一次。

#### T-05 · 2026-12-20 · r02 · 默认前端（`32913f2c1b`）+ `PLAN-1414`（`6be234d5c0`）全组实测

专树 `D:/autostack/.wt/lang-1399/auto-lang`（`plan-1399-dev`）从 `2284aa151f` 快进至 `6be234d5c02e4063967354cc453dce6059fee7cc`（与 `master` `a084ed0288` 代码树逐字相同，后者仅文档更新；`PLAN-1402` 尚未合入，不混计）。同组 `auto-down` 仍为 `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`。`Cargo.lock` SHA-256 `4e042e32a77ecfbf4f73d5f2dab9324fc5bd35fb6fac0c73c8e47f6dbbd929d1`，`scripts/test-groups.toml` `2f9da79214a3ce067cbb3fb9e83559b7d4288b28cecb0d87813bddc824190eba`，rustc `1.98.0 (88d9e12ae)` `x86_64-pc-windows-msvc`。材料根 `D:/autostack/plan-artifacts/plan-1399/auto-lang/r02/`（`CARGO_BUILD_JOBS=2`、`NEXTEST_TEST_THREADS=2`、`CARGO_INCREMENTAL=0`、禁用 `RUSTC_WRAPPER` 与 `plan-1400` 低并发并行）。

| 批次目录 | 固定组 | 结果 | 选择 / 执行 / 通过 | 过滤 / 排除 / 未跑 | 准备 | 发现 | 执行 | 调用 | `results.json` SHA-256 |
|---|---|---|---:|---:|---:|---:|---:|---:|---|
| `lang-run` | `ace-syntax` | PASS | 180 / 180 / 180 | 0 / 0 / 0 | 416.186s（三组合） | 0.951s | 6.473s | 7.444s | `b000155fc9574b786f3404a71cabed5d09ebf62d46ac6d7cb508bb59cc837c8b` |
| `lang-run` | `ace-semantics` | PASS | 308 / 308 / 308 | 0 / 0 / 0 | 同上 | 2.655s | 12.162s | 14.836s | 同上 |
| `lang-run` | `ace-lowering` | PASS | 12 / 12 / 12 | 0 / 0 / 0 | 同上 | 0.339s | 0.642s | 0.992s | 同上 |
| `source-run` | `ace-source` | PASS | 1449 / 1449 / 1449 | 0 / 1 / 0 | 599.553s | 0.478s | 44.136s | 44.651s | `b38503084c2c867ec232b34c8231ad313031d2e9e11263867c2cc4278c471118` |
| `aac-run` | `ace-aac` | PASS | 28 / 28 / 28 | 0 / 0 / 0 | 4.247s（三组合复用） | 0.664s | 13.186s | 13.865s | `a05dfcac48b43625fad8f3fb550f9f87beae9f03b97d7b6aa5e0f34af293d885` |
| `aac-run` | `ace-aac-frontend` | PASS | 4 / 4 / 4 | 0 / 0 / 0 | 同上 | 0.380s | 8.209s | 8.600s | 同上 |
| `aac-run` | `ace-aac-incremental` | PASS | 22 / 22 / 22 | 0 / 0 / 0 | 同上 | 1.314s | 5.762s | 7.087s | 同上 |
| `stdlib-run` | `ace-stdlib` | PASS | 2 / 2 / 2 | 0 / 0 / 0 | 228.123s | 0.342s | 1.661s | 2.014s | `42fcc667512d749d6d49ef175c080fa3f1af7a07343cfd534a5f2e8ba499a6df` |
| `a2x-run` | `ace-a2x` | PASS | 714 / 714 / 714 | 0 / 15 / 0 | 320.661s | 7.696s | 158.648s | 168.082s | `9b5043744be092111f07e32025e8ef8d2234c27b6c4b32a25a8b32f2a4f8f2ca` |
| `ape-run` | `auto-ape` | PASS | 39 / 39 / 39 | 0 / 0 / 0 | 241.140s（两组合） | 0.300s | 1.074s | 1.386s | `5a93f9dfc4f9fc8cb06e39a3a01db09e1163364a712a2584c50e1883382bd0bd` |
| `ape-run` | `ace-ape` | PASS | 53 / 53 / 53 | 0 / 0 / 0 | 同上 | 0.395s | 3.651s | 4.052s | 同上 |
| `infra-run` | `infra-fixed` | PASS | — / 140 / 140 | 0 / 0 / 0 | — | 0.324s | 12.387s | 12.720s | `ea430219a19079f8ff8fa7314d7b7d84c9c28392e0d0ac775794ed3ea6d73462` |
| `case-av-run` | `case-av-language-parity` | PASS | — / 753 / 753 | 0 / 0 / 0 | 7.104s | — | 82.169s | 87.893s | `b3c0ad0b1dd4376ad868fb6911f09a6cbf5b99a7a7af948359c949535197b4f0` |
| `av-run-v2` | `ace-av` | PASS | 2619 / 2619 / 2619 | 0 / 1（+5 跨目标） / 0 | 151.518s | 2.549s | 409.432s | 413.159s | `fa039dd7dff514071025124d767e08f730fa9e6e1ae9914fbe949e9e2a8eb7be` |
| `abi-run`（首败） | `ace-abi` | FAIL | 454 / 454 / 453 | 0 / 0 / 0 | 96.219s | 1.361s | 183.793s | 185.245s | `6f8170b827d4527cc387323130415890f83f5cdada2caa2ed994de00439d999e` |
| `abi-replay-short` | `ace-abi`（单例重放） | PASS | 1 / 1 / 1 | 0 / 0 / 0 | 复用 | 1.179s | 4.692s | 5.887s | `110975f815715ee355046e4fa19daaf3bcb29bdae5be4623636a93dcebeb7c17` |

上表所有通过组 `gate_passed: true`，nextest 组 `child_validation.valid: true`。`auto-ape` 与 `ace-ape` 有 39 项同名不重复计；`ace-av` 经外置 `windows_av.py` 按 2026-11-14 Windows 裁定排除 5 项 Linux/macOS 跨目标混合用例（`console_load_1041` 2 项、`stdlib_assembly_1043` 2 项、`mac_sysplat_1257` 1 项），保留原忽略 `publish_1147::pub_1147_race_helper`。`ace-stdlib` + `ace-av` + `ace-abi` 共同覆盖 `ace-stdlib-full` 触面（共享用例不重复计数）。

**首败与环境归因（均非产品回归，原记录全部保留）：**
- `av-run` 首轮 103 项失败全部为 `collections runtime: PREPARATION_REQUIRED: missing or stale runtime-dev runtime`，原因系 `windows_av.py` 绕过 `cargo` shim 导致未设置 `RUSTUP_TOOLCHAIN`，从而改变 `collections_runtime.rs` 计算的 `build_key`；补设 `RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc` 后 `av-run-v2` 2619/2619 全绿。
- `abi-run` 唯一失败 `source_foreign_formal_cache_discovery_budget_keeps_pointer_and_repairs_without_production`（`MoveFileExW` `os error 3`，`abi-replay-one` 同环境复现）：因 55 字符 `AUTO_PLAN_ARTIFACTS` 路径叠加子目录与临时文件名触及 Windows `MAX_PATH`（260 字符）。改用短临时根 `D:/t9` 后 `abi-replay-short` 1/1 PASS（5.887s）。建议后续在 `crates/abi/src/source_publication.rs::atomic_replace` 补 `\\?\` 长路径支持（不在本案改产品码）。
- `stdlib-prep` 与 `case-av-prep` 首次 CLI 分别因取消残留非空目录和误传 `--debug-tools`（rc=2）重跑为 `stdlib-prep-v2` 与 `case-av-prep-v2`。
- `run_w1_t05.ps1` 首版 `Invoke-Step` 因 `Tee-Object` 污染函数返回值提前取消，已修复为 `Add-Content`；已完成的 `lang-prep`/`source-prep` 复核有效后复用。

**宿主工具审计、反控与 W4 接手：**
- `m35_group_audit.py`（12.435s rc=0）与 `--diff r01/D2.json`（0.093s rc=0）：173→174 组（173 未变，新增 `ace-aac-frontend`）。
- `test_m35_group_audit.py` 7/7 OK（57.969s）、`test_m35_windows_regression.py` 13/13 OK（0.491s）、`test_aunix_transfer.py` 46 tests OK / skipped=3（5.061s）。
- `test_aunix_cross.py`：4 ok / 9 fail / 1 error（`Host C compiler (cc/gcc) required for native ELF test helper`）——属 Linux/Spark 专测，按 Windows 裁定不在此机执行，对应 W1 键 `1386` 在 `actual-w1.csv` 诚实保持 `待验`。
- **V-06 反控**（`r02/v06_controls.py`）：5/5 通过（0.004958s，SHA-256 `3f680ff6cb97b7632a20687e3e9c418badf987f5be346991675eb87604a54b76`），验证旧 `Cargo.lock`、同数换名、零执行、`child_validation.valid=false`、`gate_passed=false` 均被拒。
- 已生成 [1401](1401-m35-windows-milestone-signoff.md) `r01/delta05/actual-w1.csv`（34 键：**33 通过 / 1 待验**，SHA-256 `97b4b65579857648259391ff4bc4ea03ee81e925c2d917d5004951fbfca318a3`）。默认前端回退方式：`--no-default-features` 或 tag `pre-autoparser-default`（`d29d7d9e69`）/ `6de0a9ac6a`。

**交接 · work · r2 · 5/8，下一步 T-06。** 待 W4 汇齐 W2/W3a/W3b 及 Spark 未交付项冻结最终候选后，按差额完成 T-06～T-08。

#### 2026-12-20 · T-05 补核 · SHA-256 身份

原 33/34 是 r02 的首次提报。W4 对照发现 r02/audit_r02_complete.py 把 4d39dd56b5、63068839be 的 sha16 两键均指向 ace-aac 与 case-av-language-parity，实际检查在 auto-test-cases。保留原表和两个原始引用。对这两键改用 1400/r04 同一修复候选 `bcaa0f266170dcbf9db6c824adb86a6dcd8f9955`，见 [1400](1400-m35-windows-native-abi-acceptance.md)。

- cargo t auto-test-cases --select-only、--prepare-only --debug-tools、--run-prepared，选择 0.2678217s，准备 103.7090912s，运行 6.0736302s（发现 0.33169s，执行 5.07816s，含清理），exit 0/0/1。逐一核对 libtest-json-plus 和子项，实跑 43 项，37 通过、6 失败，0 原忽略，无超时。prepared.json SHA-256 `ab6e4664de69517f8064bd37903324748439ee7e0446e191a378960eca4218be`，results.json 为 `ba293be6e8959fa34b42cbc9f325073d3f087dd7c1860d69cd72490f3b2f9fc3`。
- 4d39dd56b5 的 obligation_ledger 9/9，985 台账 159 条引用对应 29 个文件，匹配。63068839be 的 aac_baseline 3/9。v01～v06 先后在 profile.identity.design59 报 9C1280042AD15C33 与 A85FF540C46BF13E 不同，后续断言未全部到达。追溯 63068839be 的合同 11/11 匹配，6be234d5c0 与 350d496cc1 已有 design59、roadmap、source-mod、source-hir、grammar 五处失配。1415 又改变 grammar 的文件摘要，失配数仍为五。均按原字节核验。详见 [D-1399-01](KNOWN-DEBT-AND-RISKS.md)。
- 更正后按早验原键追踪为 32 项有通过依据、1 项失败、1 项留 Linux/Spark 确认。此处跨提交记录各键历史，未形成同版正式签收。冻结时受影响项按实际输入重验。不以 1415 原生 AAC 修复冲销本组失败。

反向复现。1399 原专树 `6be234d5c02e4063967354cc453dce6059fee7cc` 以同一固定组和原 FFI 依赖版本重放。r02/pin-audit 保存。--select-only 0.2573206s，准备 27.9922149s，运行 6.3265454s（发现 0.3535665s、执行 5.2981814s），exit 0/0/1。与 1400 r04 对比 43 个键及全部终态逐项相同，六个失败均先报 profile.identity.design59，0.0009614s。历史版 results.json SHA-256 `649cc4f6af88a0d00576ac157c7a48bf6d619751633b711d12686bd9d4e7cb00`。

#### T-05 补核 · 1402 与 1415 的消费

复用同版 `bcaa0f2661` 的 [1400 r04](1400-m35-windows-native-abi-acceptance.md) 实跑，ace-av Windows 2621/2621，含新增的 DLL 恢复与释放。共享语法 180/180、源 1449/1449、可移植 AAC 28 + 4 + 22 全过，详见 [1415 §9](archive/1415-aac-windows-grammar-and-contract-parity.md)。原忽略、跨目标和性能排除保留。W4 增量 06 的两个新增 W1 键均有本地通过证据。旧键和新键按历史来源合计 **34 有通过依据、1 失败、1 待验**。D-1399-01 继续阻止 W1 签收。

#### T-05 修复复验 · 2026-12-20

[1416](archive/1416-aac-baseline-identity-reconciliation.md) 实施 `3167f093cf38e256a21b810cac1ef66b67b7927f`，原路径与合同保留。11 个身份逐一核准。cargo t auto-test-cases 以 --prepare-only --debug-tools 和 --run-prepared 复验，准备 207.8431606s，运行 7.2874485s，发现 0.38855s、执行含清理 6.14947s。与 6be234d5c0 和 bcaa0f2661 的原名单相等，**43/43**，其中 aac_baseline 9/9，obligation_ledger 9/9。未选 136，无组内跳过或超时，真实子项通过。results.json SHA-256 `4344f5e874f693e79a4394a14c8b9a71be8b1be1ffe8b7776e7e0135a4351b57`。D-1399-01 原六项失败已闭，按来源共 35 项有通过依据、1 项待专机确认，正式结论仍待 W4 冻结。

#### T-06 前置增量 · 合并版 Windows 宿主

2026-12-20。在专树 `lang-1399` 执行 `git pull --rebase --no-autostash --no-recurse-submodules --no-tags origin master`，从 `6be234d5c0` 快进至 `0f7dfb336cc4b21e955bcafbed334070a95d158a`，auto-down 为 `48cd962fbd`。相对 r02，宿主清单中 ace_linux_suite.py、Cargo.lock 有变。保存旧 r02/host-1386 输出 SHA-256 `0e48fd1d82968649f7843c816fbde2004644ca23007307036f3ef98710084662`。同脚本逐字节复制至登记的 r03/host-1386，`python -B host.py` exit 0，内部 1.912s、整命令 2.052s，21/21，顺序及键与原表相同。脚本和新 results.json 的 SHA-256 分别为 `c86687971f0f35e606e0afca35594e61107bafba2389ce108487f4d7b7409420`、`ecddfbd209539531f765a86ab5900fc6e5e2a42d76fdea4973629fd15ce517c1`。

1386 的 Windows-native 只接工具定位及宿主隔离。逐个核 rustc、cargo 1.98.0、Zig 0.15.1 和 rust-lld（f436ddda）的显式解析与 PE 头，核缺件、Spark 描述符和六个污染变量被拒、子进程环境与原环境隔离。保留上次 test_aunix_cross.py 的 4/9/1 原始记录，Linux、WSL 不计本机执行。按 [W4 合并核验](1401-m35-windows-milestone-signoff.md) 的 `fda1fc01fd` 至本版非文档零差，复核 4312 个原始终态和六组子校验，复用其中语法 180、源 1449、AAC frontend 4、bridge 12、AV 2624 和 43 项原组，不重复累计。其余 AAC、增量、标准库和实际消费仍逐项核对，T-06 等 W4 冻结。

另接 [1410 V-03](archive/1410-web-lib-list-terminal.md) 的 Windows 原生 718/718 及 66 个交接键，测试范围较旧版多 4 项 web_lib。首轮 Python 环境的 12 项失败和同一份归档实跑全绿分别保留。

**2026-12-20 · 排期核对**　[顺序 1 · Windows](../design/strategy/v06-m3-m35-execution.md#windows)。W1 按 T-06 核 Windows 语言、标准库和可移植 AAC。接 W4 冻结，分列 1386 的 Linux 工具验证。 本次仅更新分工，未新增实测或签收。

#### T-05 补差 · r04 · 合并版 `00145dec1b` 与 1413 修复版 `5c9ce2ab25`

2026-12-20。T-03 未冻结，先对 `0f7dfb336c` 之后合入 master 的非文档改动补差：1413 的 `a2r-std`（env/fs/http/json）与 `auto-host-runtime/a2r_std.rs`、1410 的 `a2x-rust/web_lib.rs`、1417 的 `av/coff_admission.rs`、1421 的 `scripts/fixed-tests.py`、`fixed_cost.py` 及 Python 测试，另含 1417 的 `native/tests/cases/cache_tier.rs`（归 W2）。`Cargo.lock` `5808a67e99459d7142c40ace3ca1022b62340841a8e63e108ccb2b872d611c40`、组表 `2f9da79214a3ce067cbb3fb9e83559b7d4288b28cecb0d87813bddc824190eba` 及 1044 合同 TSV 在此区间零差异，auto-test-cases 43/43 的 1416 证据输入未变，本轮不重跑。专树先快进至 `00145dec1bd931a6967ed85acac051074b3f1ae3`，后再快进至 `5c9ce2ab2581ea6ff138049bcd9fcb378c05c703`（仅多 `a2r-std` 测试代码与文档），auto-down 仍为 `48cd962fbd`。材料根 `D:/autostack/plan-artifacts/plan-1399/auto-lang/r04/`，`CARGO_BUILD_JOBS=2`、`NEXTEST_TEST_THREADS=2`、`CARGO_INCREMENTAL=0`、`RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc`。开跑前按单实例规则等其他任务的 cargo 退出，等待 2842.1s，19:08:42 起。

| 批次目录 | 版本 | 固定组 | 结果 | 选择 / 执行 / 通过 | 排除 | 外层（准备 / 运行） | `results.json` SHA-256 |
|---|---|---|---|---|---:|---|---|
| `a2x4-run` | `00145dec1b` | `ace-a2x` | PASS | 718 / 718 / 718 | 15 | 800.706s（四组合）/ 216.397s（四组合） | `b0200ec223c0655cb04cfe32a64945991817d671131728ad05b64d74a07fd210` |
| `a2x4-run` | 同上 | `auto-generation-core` | PASS | 63 / 63 / 63 | 0 | 同上 | 同上 |
| `a2x4-run` | 同上 | `a2r-std` | **FAIL（首败）** | 118 / 118 / 117 | 0 | 同上 | 同上 |
| `a2x4-run` | 同上 | `auto-host-runtime` | PASS | 143 / 143 / 143 | 0 | 同上 | 同上 |
| `infra-run` | 同上 | `infra-fixed` | PASS | — / 148 / 148 | 0 | — / 11.631s | `94eff6814cca1d42a6868be7fddd8b31b4a5956ecb2ab6dfc0cbe42f6251bd7a` |
| `av-run` | 同上 | `ace-av` | PASS | 2624 / 2624 / 2624 | 5 跨目标 + 1 原忽略 | 346.855 / 441.734s | `84b063e7568ebe75e4c48f71e9c30af90871b996cf6df42179be45ae129062de` |
| `case-a2r-run` | 同上 | `case-a2r-language-parity` | PASS | 670 项检查 PASS，0 FAIL | 2086 条 `probe/NOT_RUN`、348 条 SKIP 为原选择条件 | 902.960 / 90.603s | `493544bf1c75eb22ca6e6210a1983cf3454dc0bd8165b2c2f408211a7e023a82` |
| `a2r-std-one-run`（单例重放） | 同上 | `a2r-std` | **FAIL（确定性复现）** | 1 / 1 / 0 | 0 | 2.074 / 1.993s | `caacae8300bf110c46b47c2da018d0c3977e1a67a7bdc02497b23fc51263d5ba` |
| `a2r-std-fix-run` | `5c9ce2ab25` | `a2r-std` | PASS | 119 / 119 / 119 | 0 | 7.936 / 31.906s | `f7ef42e9398fa6e365cc7845f7fad5124cd47130bc4870efcdb4d121a941c5c8` |
| `case-av-run` | `5c9ce2ab25` | `case-av-language-parity` | PASS | 753 项检查 PASS，0 FAIL | 2003 条 `probe/NOT_RUN`、348 条 SKIP 为原选择条件 | 283.053 / 128.478s | `51308795887137b57553287869d1114d6e7fea8207d7a1e309da5faea791eb2c` |

通过组的 `gate_passed: true`，nextest 组 `child_validation.valid: true`，`not_run` 与 `errors` 均空。`a2x4-run` 的总 gate 为 false，仅由 `a2r-std` 一项失败造成，其余三组各自的逐例终态与子校验有效。`ace-av` 沿用 r02 的 `windows_av.py`（SHA-256 `0f65e90a…`，逐字节相同）按 2026-11-14 裁定排除 `console_load_1041` 2 项、`stdlib_assembly_1043` 2 项、`mac_sysplat_1257` 1 项。相对 `00145dec1b`，`5c9ce2ab25` 的非文档差异只有 `a2r-std/src/{fs,env}.rs` 的测试代码，故产品结果只重验 `a2r-std`，其余按输入未变沿用；`case-av-language-parity` 是 r02 之后唯一受 `coff_admission` 影响而未重验的组，一并补验，753 与 r02 同数。

**首败与归属。** `a2r-std fs::plan1413_fs_tests::v02_read_dir_dotfiles_unicode_case_and_missing_distinction` 在 `fs.rs:549` 断言失败，`read_dir` 返回 `[".hidden", "Case.txt", "中文 文件.txt"]`，缺 `case.txt`。单例隔离重放输出逐字相同，排除并发因素。原因是 1413 新增的夹具在同一目录先后写 `Case.txt` 与 `case.txt`，Windows 的 NTFS 不区分大小写，第二次写入覆盖第一个文件，磁盘上只有 3 个名字。`read_dir` 实现原样列出磁盘内容，其余 117 项全过，不属产品回归。该夹具条件在 Windows 上不可表达，Spark 的 Linux 实测不会触发。同期负责 1413 Windows V-04 的会话独立得到相同首败，以 `14dbc71568` 把 `case.txt` 的写入与断言限定为 `#[cfg(not(windows))]`，Windows 改写并断言 `lower.txt`，另增 Windows 专属 `local_data_dir` 测试，产品代码零改动，随后归档 1413（`5c9ce2ab25`；2026-12-21 r2 已按分工修订重新开放）。本案未改产品、预期或跳过条件，首败与重放原件保留。修复版 119/119 含三个 plan1413 用例。

**本轮脚本失误（均未执行产品，不计通过）。** `select-av` 的静态 `--select-only` 误带 `--out`，rc=2；`case-a2r-prep` 首次对 Case 组误传 `--debug-tools`，rc=2、零执行、未产预制，改以 `case-a2r-prep-v2` 重跑。`run_w1_r04.ps1` 首版一处多余括号被 PowerShell 解析拒绝，未启动任何步骤，经 `Parser::ParseFile` 零错误后重跑。`case-av-prep` 首次对 Case 组再次误传 `--debug-tools`，rc=2、零执行，去掉后重跑；重跑脚本只改了步骤名，输出目录仍为 `case-av-prep`、`case-av-run`。

**W1 结果表。** 按 [W4 delta08](1401-m35-windows-milestone-signoff.md) 的 47 个 W1 键生成 `r04/actual-w1-r04.csv`（SHA-256 `7c03535d14f08c9a350dded954353ff42a38ac2b922aa090ce8da88fb1133c1e`）：**41 项有通过依据、6 项待验、0 项未闭失败**。待验为 1386 交叉工具的 Linux `cc/gcc` 部分（留专机）、1406 原生 AAC 的同版控制（原生五组归 W2）、1407 V1·V2 的 migration-inventory 语料、1407 V3 的 Windows 适用性、1408 V-06 的范围与回退、1409 的手动回退实切。41 项中多数的历史证据取自各自原版本，表中逐项注明证据版本，冻结时须按输入适用性重核。生成脚本 `build_w1_r04.py` 首版键与证据错位一项，逐键打印核对后更正。

**V-06 反控补强（`r04/v06_controls_r04.py`）。** 以当前锁 `5808a67e…` 对 r04 的 `ace-av` 和修复版 `a2r-std` 两份真实回执各做 7 个变异副本：旧锁、同数换名、零执行、`child_validation.valid=false`、`gate_passed=false`、只换组名、单项终态改 failed，**14/14 全部拒绝**，0.091s，结果 `v06-controls-r04.json` SHA-256 `c7a86460a3e96b06553ed1f3cfa5b04132dd5c23eee90a715f5affea55707c78`。其中“只换组名”一项是本轮新发现的核对器缺口：r02 的 `v06_controls.py` 及本轮首版核对器只比对用例集，不比组名，换组副本被放过；补上组名比对后拒绝。r02 的 5/5 记录原样保留，但不覆盖该项。此为 1409 V-03 在 Windows 回执上的变异控制证据，仍属冻结前实测。

**交接 · work · r2 · 5/8，下一步 T-06。** 以上均为冻结前实测，不构成同版正式签收，T-06～08 不勾选。W4 的 delta08 表把全部 W1 键列为待验且 T-03 未冻结；冻结后按实际输入重核历史键与本表中标明待重核的项。专树在 `5c9ce2ab25`，干净，无产品改动，无新增仓内用例。

### 2026-12-21 · stage: new · PLAN-1399 · revision: 3 · outcome: pass（仅分工修订） · next: work（T-06）

用户确认两台主机、四种系统与架构组合。原计划 r2 文本 SHA-256 为 `d4c34d2097b12bac48c1e8841928154e8f264f34990c7fc0c58a6c38eb9b337a`。本次仅修订计划，未新增验证通过项。此前排期和等待条件保留作历史，当前按 §§4、6～8 及 [分平台交接表](../design/strategy/v06-m3-m35-execution.md#handoff) 执行。

接收 1413-W。保留原有验证和未决项，按本版分工完成目标环境的实测或签收核对。

采用版本、工具或场景变化时，原证据仅供对照，补验受影响项。本次修订不扩大执行、发布或环境操作授权。

### 2026-12-21 · work · r05 · `8132195d86` 增量与 `1413-W` 复核

- **候选基线**：`auto-lang@8132195d86f69f3b150941b2f3fb1e0c8b9825e9`（`Cargo.lock` SHA-256 `5808a67e99459d7142c40ace3ca1022b62340841a8e63e108ccb2b872d611c40`），材料区 `D:/autostack/plan-artifacts/plan-1399/auto-lang/r05/`。Windows x86-64，未跑 Linux/WSL。
- **变更影响核对**：自 `4ff17c14c0` 至 `8132195d86` 的非文档差异仅 `crates/auto-terminal-core/src/engine.rs`（`0d6835774a`，Linux `.so` 解析与 ABI 符号校验）。`cargo tree -e normal,dev -i auto-terminal-core` 显示 `auto-host-runtime` 及其上层消费者受影响；`ace-a2x`、`a2r-std` 未受 `4ff17c14c0` 后改动影响。
- **本轮实跑（全部 exit 0，`w1-1413w-targeted.log` SHA-256 `e22eebcd6aa626f6ecabcef048a42864b109509e789f1d62268fc7e5674d404e`）**：
  - `auto-terminal-core`：`7/7 PASS`（`0.11s`）。
  - `auto-host-runtime`（`w1-host-and-6key-audit.log` SHA-256 `651356bc25f95048b0f801ba25667a6636ab0c49bddeea2da2677f98503e8675`）：lib `143/143 PASS`（`1.91s`）+ doc-tests `5/5 PASS`（2 ignored，`4.22s`）。
  - `1413-W` 定向：`auto-generation-core --test plan1413_app_backend` `5/5 PASS`（`0.22s`）；`ace-a2x-rust --lib web_lib::tests` `11/11 PASS`（`0.05s`）；`a2r-std --lib -- plan1413` `3/3 PASS`（`0.00s`）；`auto-generation-core --lib plan910_tests`（`/STACK:268435456`）`12/12 PASS`（`0.21s`）；`a2r-std --lib plan727_execute_queued_deadline_bounded` `1/1 PASS`（`0.72s`）；`ace-a2x-ts`（7 个二进制 `20+25+3+17+7+4+6`）`82/82 PASS`（覆盖 32 个 Node 依赖与 `tsready_976`）。
  - 结合 `25b79285a9` 的完整 4 组 `1043/1043 PASS`（含 66/66 MSVC 清单）与 `dep-impact.log` 无影响证明，`1413-W` 主测部分具备复核依据（仍待 W4 最终冻结）。
- **可移植 AAC 与 1408 审计**：`tests/incremental`、`tests/aac-frontend`、`tests/aac-support`、`crates/source-ast` 自 `6be234d5c0` 零差异（仅 `crates/aac-bridge` 有变，W2 r07 已验 `12/12`）。`python -B scripts/m35_group_audit.py --repo-root D:/autostack/auto-lang --out .../group-audit-8132195d86.json` exit 0（SHA-256 `f8e1e4e0462ec0fbb24af5048877b60b655ad8d9c59f83a8e864b668f93ec0f2`）。
- **6 个待验 W1 键状态不变**：`1386`（Windows 宿主隔离 `21/21`；Linux `cc/gcc` 腿归专机）、`1406`（可移植组未变，待冻结）、`1407 V1·V2`、`1407 V3`、`1408 V-06`、`1409 V-03·04`（待冻结/手动回退实切）。**`T-06` 保持开放（`5/8`）。**

### 2026-12-21 · work / review / merge · r06 · 候选 `3d0aafb620` 最终验收、复审与归档（8/8）

- **冻结语言候选**：`auto-lang@3d0aafb620586d2f24c4eb7a63eec7548a0ddb4c`（含 `D-1400-08` `4ff17c14c0`、`D-1400-10` `17e965dd5c`、`D-1400-09` `3d0aafb620`），`Cargo.lock` SHA-256 `5808a67e99459d7142c40ace3ca1022b62340841a8e63e108ccb2b872d611c40`，`scripts/test-groups.toml` `2f9da79214a3ce067cbb3fb9e83559b7d4288b28cecb0d87813bddc824190eba`，同组 `auto-down@48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`。Windows x64 MSVC only，未跑 Linux/WSL。
- **T-06 同版固定组实跑（`r06`，全部 `gate_passed: true`、`child_validation.valid: true`、`errors: []`、`not_run: []`）**：
  - `w1-run/results.json`（SHA-256 `98026c075d05fba96f64e425709c153d31ab0759ce1adecf7582e40344f56312`，准备 `962.084s`、运行 `269.463s`）：`ace-aac` **28/28**、`ace-aac-frontend` **4/4**、`ace-aac-incremental` **22/22**、`ace-stdlib` **2/2**、`ace-syntax` **180/180**、`ace-semantics` **308/308**、`ace-lowering` **12/12**、`ace-source` **1449/1449**、`ace-a2x` **718/718**（相对 r04 `added=[] removed=[]`）、`ace-ape` **53/53**。
  - `case-av-run/results.json`（SHA-256 `570d937f036d0fe9a3aaf42f6a4e866ccc04260600a9bd67dcee3d1f440338dc`，准备 `33.493s`、运行 `96.562s`）：**753/753**。
  - `case-a2r-run/results.json`（SHA-256 `de43d903df36209a0997466b21ed44667428cf410249c7a624d620ec2cebabd1`，准备 `42.634s`、运行 `77.492s`）：**670/670**。
  - 同版复用（零重复计数）：[1400](1400-m35-windows-native-abi-acceptance.md) `r09/batch-all/run/results.json`（`a1a04b54b33e5249…`）覆盖 `a2r-std` **119/119**、`auto-ape` **39/39**、`auto-generation-core` **63/63**、`auto-host-runtime` **143/143**、`auto-terminal-core` **7/7**、`auto-test-cases+case-pilot` **43/43**、`infra-fixed` **148/148**；`r09/gen1-only-run/results.json`（`b705579304f407a8…`）覆盖 `ace-av` **2624/2624**。
- **`1413-W` 主测通过（`@3d0aafb620`）**：`ace-a2x` **718/718**（含 `ace-a2x-ts` **82/82**、`tsready_976` **6/6**、`tsready_02_worker_identity_daily_emit_and_run` OK、`web_lib::tests` **11/11**），`auto-generation-core` **63/63**（含 `/STACK:268435456` `plan910_tests` 与 **5/5** `plan1413_app_backend`），`a2r-std` **119/119**（含 `plan727_execute_queued_deadline_bounded` 与 **3/3** `plan1413`），`auto-host-runtime` **143/143**。
- **6 个原待验键全部闭合**：
  - `1386`：`r06/host-1386/results.json`（SHA-256 `829f2b4444d9dbdc19e2c88b05e7aa3bc9dd304d66ce52215883fcdc0d4b986a`）**21/21 PASS**（`1.096s`）；Linux `cc/gcc` `test_aunix_cross.py` 按 2026-11-14 裁定不在 Windows 执行（Spark 归档 `1386 §9` 已验 14/14）。
  - `1406-W1-files`：`r06` `ace-aac` 28 + `frontend` 4 + `incremental` 22 + `ace-stdlib` 2 + `r09` W2 原生五组全绿。
  - `1407 V1·V2`：`auto-case migration-inventory --schema-version 2` + `ace_linux_inputs.py` 输出 `semantic_sha256 = 2f559ee118efa3b0fa407606101f5768e8179d399598987e528564fe0c185335`（**2,174 行**，与 `1407 §9` 逐字相符，`lang-inputs.json` `1c516cd1…`）；AV/A2R 变异与复原反控（`1078` 14↔17、`1085` 42↔43/缺 `lib.at`/复原）**14/14 PASS**（`controls-results.json` `b2cb8624be485a2be08911f3821ccf68dbd857e03326472cfccc38ff5694c29c`）。
  - `1407 V3`：`ace_linux_inputs.py --stdlib`（5 用例 / 17 行，`e66358ac…`）+ `ace-stdlib` **2/2** + `r09` `ace-av` **2624/2624**（含 87 项 HTTP/loopback 与文件原子替换）。
  - `1408 V-06`：`m35_group_audit.py` 174 组 + `--diff` 对比 D2（rc=0，仅新增 `ace-aac-frontend`，`a2r-std` 由 `candidate_runnable` 改为 `mixed_split_required`）。
  - `1409 V-03·04`：`test_m35_windows_regression.py` **13/13 OK**（`0.712s`）+ `V-06` 变异控制 **14/14 拒绝**（`v06-controls-r06.json` `607700900c433e17421ebf7777a010ff617c1499892a81064917ec4bf98904e0`，`0.080s`）；回退参数 `--no-default-features`、`pre-autoparser-default`、`cargo t <group>` 已核。
- **T-07 独立复审（outcome: pass）**：AC-01～04 与 V-01～06 逐项对照 `actual-w1-final.csv`（**47/47 通过，0 待验，0 失败**，SHA-256 `0ed244d743b5da337679d85fdc9f02dcc935a0cac44b660833ef0518db02dd40`，已拷贝并由 W4 `delta12/ingest12.py` 独立核验入账，总账 `actual.csv` `c18b3e54…`、`ingest.json` `0ad5b137…`）。本案零产品代码改动，零新增告警，规范增量 SD 为空。
- **T-08 归档与清理（2026-12-21）**：`wt-guard.ps1` 核查 `D:/autostack/.wt/lang-1399/auto-lang` 与 `D:/autostack/.wt/lang-1399/auto-down` 均为 `clean` 后移除双工作树、分支 `plan-1399-dev` 与空组目录；确认无 reparse point 与活动进程后删除 `D:/autostack/plan-artifacts/plan-1399`（**109,153 文件，4,959,212,749 字节**）；已保留 `plan-1401/r01/delta12/actual-w1-final.csv` 与 `.retention/policy.json` 登记。清理后 D 盘可用 **107.25 GB**（含 `1400` 同批清理）。**未签边界**：`UI-278`（W3a 59 键）、`OS-102`（W3b 120 键 + Aunix H4）及 `test_aunix_cross.py` Linux 专腿归各自责任方。

## 10. 待澄清事项

原提交不可用、用例变化、预制缺失或工具版本改变由 W1 先查来源。证据不足先保留待验，核清替代检查范围后再跑。不得向 Spark 要求逐案重开。
