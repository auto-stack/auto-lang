---
plan_id: PLAN-1399
status: executing
feature_name: M3.5 W1 · 语言、AV/A2R、标准库与 AAC 可移植路径的 Windows 验收
author: [Codex]
created_at: 2026-12-19
updated_at: 2026-12-19
plan_revision: 2
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-a2r, auto-ac]
current_step: 2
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

## 7. 验收标准

| ID | 阶段 | 关闭条件 |
|---|---|---|
| AC-01 | work | V-01、02 覆盖 1394-r02 的实跑或有明确映射的等价重验，来源和差额可复算。 |
| AC-02 | work | V-03 受影响共享语言、标准库和实际消费者结果齐全。 |
| AC-03 | work | V-04、05 可移植 AAC 与原 Windows 支撑链闭合，原生项已交 W2 具名接收。 |
| AC-04 | work | V-06 候选下逐项有真实结果或获准的排除，W1 无未闭失败，已交 W4。 |
| AC-05 | review | 独立复审全部工作条件，核原件、覆盖、反控、失败与重放，排除同数换项、假通过及过期证据。 |
| AC-06 | merge | 冻结采用版本的必要并集已验，结论和未覆盖边界已交 [W4 · 1401](1401-m35-windows-milestone-signoff.md)，复核变更及回退依据，完成归档和本案清理。 |

## 8. 执行步骤

- [x] T-01 · work · 从 1394-r02、1395 和主线差异提取 W1 检查，先和 W2 确认共享组。V-01，AC-01。
- [x] T-02 · work · 接 T-01，核 D0 身份、D1 组定义、D6 适用范围，重建原请求并验错件。V-01、02，AC-01。
- [ ] T-03 · work · 接 T-02，按 §6 验语言三组与同版消费者，保留首次结果并独立核内部结果。V-02、03，AC-01、02。
- [ ] T-04 · work · 接 T-01，可独立准备。核 AAC 七组和新增 target，跑支撑、前端、真实 AV 与增量恢复。V-04、05，AC-03。
- [ ] T-05 · work · 接 T-03、04，补实际共享变更和标准库消费者，登记 Windows 专属与 W2/W3 接手证据。V-03、06，AC-02、04。
- [ ] T-06 · work · 接 T-05 和 W4 最终候选，复核身份、重验差额和修复，交本期结果表及回退说明。V-06，AC-04。 同时交 M3.5-W 的来源键、复用依据和未闭项。
- [ ] T-07 · review · 接所有 work 项。独立复核 AC-01～04、V-01～06，抽查一次真实原始结果和一项变异拒绝，核来源、遗漏、警告及规范影响。记录提交和结论。AC-05。
- [ ] T-08 · merge · 接独立复审通过。核冻结后差额并重跑受影响项，写 §9、更新路线和归档链接，登记接收范围。按本仓守卫核本案材料与工作树清理，未闭项不得冒签。AC-06。

## 9. 复审记录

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

## 10. 待澄清事项

原提交不可用、用例变化、预制缺失或工具版本改变由 W1 先查来源。证据不足先保留待验，核清替代检查范围后再跑。不得向 Spark 要求逐案重开。
