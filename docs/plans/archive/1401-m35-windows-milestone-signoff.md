---
plan_id: PLAN-1401
status: archived
feature_name: M3.5 W4 · Windows 与 Aunix x64候选对账、差额复验和里程碑签收
author: [Codex]
created_at: 2026-12-19
updated_at: 2026-12-22
plan_revision: 4
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-abi, auto-av, auto-ac]
current_step: 8
total_steps: 8
---

# [PLAN-1401] M3.5 W4 · Windows 与 Aunix x64候选对账、差额复验和里程碑签收

## 0. 变更摘要

**Windows 负责总账和最终结论。T-01、02 现在即可开始。** 不要求先完成 W1～W3。最终签收必须收齐其适用项。W4 分签 Windows 原生与 Aunix x64 非图形及 Wayland 现场范围，S5d 用同一候选联合核 Linux。不得等待 S5d 先签，也不负责创建版本标签或推送发布。

**r4 · 仅本期沿用 W4。** M3.5-W 由 1399、1400、UI-278 分工，M3.5-A 由 OS-102 汇总。T-03 确认两案共用的冻结版本，平台各自签收，不互等。后续各期两份计划直接交里程碑收尾。

## 1. 目标

从实际交付反查全部 Windows 与 Aunix 现场责任，逐项对应到可核实的同版实测或已批准的不适用。找出缺交接、旧结果、计数重复、未闭回归和回退缺口。确保 Spark 普通案可独立归档，平台责任在归档后仍可追到关闭。

## 2. 架构方案

| 阶段 | 输入 | 输出 |
|---|---|---|
| 范围准备 | 上次已验边界、版本路线、当前主线、在途/归档及历史请求 | 预期检查清单，W1～W3 唯一责任分配 |
| 候选冻结 | 本次各仓实际采用提交、依赖、工具、配置、公开入口和例外 | 编号明确的候选清单，各线共享范围与重验触发 |
| 验收与修复 | 分线 §9、真实结果、失败、修复和变更差异 | 逐项判定、未闭列表、被替代证据和受影响重验 |
| 收口 | 无未解释差额的候选 | 两种目标各自的结论、适用范围、回退入口、交 S5d 的证据索引 |

## 3. 技术栈

Git、PowerShell 7、仓内正式结果、按需 Python 标准库离线核对。接受有同等信息的各仓原生报告，不强迫 UI、OS 或人工交互转换成 D6 格式。

## 4. 需求分析与背景调查

依据 [v0.6 总路线](../roadmap-v0.6.md#v06-m35)、[Design 83](../design/83-spark-native-linux-and-arm64.md#windows-acceptance)、[本期分派](../design/strategy/v06-m35-delivery-roadmap.md#w4) 和[交接指南 §9](../guides/m35-spark-execution.md#w-handoff)。2026-12-19 用户批准 W 线，Spark 对已交付的 Linux 范围独立归档。以各仓已采用版本、交接记录和实际消费者确定本案范围。

- [1399](archive/1399-m35-windows-language-aac-acceptance.md) 管语言、AV/A2R 与 AAC 可移植范围。[1400](archive/1400-m35-windows-native-abi-acceptance.md) 管 Native、Win64、FFI、PE 与二进制消费。[UI-278](../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md) 只管 Windows 原生。[OS-102](../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md) 管 Aunix x64 非图形、Wayland 与 OS-100 的现场 H4。下文 W3 均包含 W3a 和 W3b，各按独立目标出结果。
- 已归档 1394 的 `1394-r02` 仍有 Windows 待验。D0 的历史 175 例、D1 静态审计、1396 工具试跑都不自动覆盖新候选。X4 的两份计划算一个能力，UI-276 与 AGE 同号，查完整文件名和修订。
- [本期设计](../design/83-spark-native-linux-and-arm64.md#delivery) 保留 Linux 实机、默认切换和恢复边界。S5c 和 D7 可先取 W1～W3 的分项数据，最终交付不能用成本表代替通过。

## 5. 详细设计

### 5.1 开工与记录

Windows x64 MSVC 主办。先在主检出核本案修订与在用树，在 `D:/autostack/.wt/lang-1401/auto-lang` 使用唯一 `plan-1401-dev` 分支。冻结候选只读验证，跨仓按同组真实检出、锁定提交和批准的依赖根解析，不能以链接替代。开工登记 `D:/autostack/plan-artifacts/plan-1401/auto-lang/<round>/`。下文 `$P` 是该轮已登记的绝对目录，每次执行用新子目录。原始结果、变异副本、截图和日志不得入库。每次变更后在主检出 §9 留必要摘要、命令、可重建输入与下一步，不能仅留将被清理的路径。

### 5.2 建立预期全集

1. 在 auto-lang、auto-ui、auto-os、auto-man 和实际受影响应用/发行仓分别核上次 Windows 签收提交与本期候选。无历史基点的仓从首次被采用版本调查。列变更提交、未关联计划的修复、依赖锁、gitlink、入口和配置。跨仓不可凭同名分支判定同一版本。未推送或无法取得的候选注明未收到。
2. 将路线、Git 差异、在途及归档计划 §9（旧版查实际复审章节，含各仓 archive 或 archived 目录）、显式例外与历史已知失败取并集。先对本期 S/X/D/L 的 40 个单元逐项标覆盖或待立状态。含未来 10 项的检查在交付时追补，不用当前 35 个已立项数作最终分母。W1～W4 是验收流程，W4 自身不能递归等待，W 线自身若有产品改动仍纳入受影响集合。
3. 定义来源键为 `里程碑/仓/完整计划文件名或变更提交/AC或接口/目标/检查名`。候选修订单列，换版不丢原记录。同一组一次执行支撑多项，结果按真实测试身份去重，责任按来源键保留。跨界样例按消费者拆开，例如 FFI 调用归 W2、使用它的桌面动作归 W3。复用给出引用，不重复计入执行量。
   保留 spark_native、aunix_ssh、windows_native、aunix_wayland 四列，另列执行位置、架构、图形协议和 CLI/ABI 检查键。OS-102 领取 x64 非图形与桌面两组，SSH 仅为传输或执行方式。UI-279 对应宿主嵌套协议，OS-103 是独立 ARM 来宾。查 L1、L2 的适用性和结论，纯实验无目标消费者写明依据。不得把来宾尝试失败直接当 x64 失败或要求 ARM64 正式发行。
4. 给每行指定唯一 W 主验、接收人、受影响平台、预期、用例或动作、早验条件、失败负责人及回退入口。纯 Linux 项写出无 Windows 消费者的依据和审核人。不能因机器不可用、来源计划已归档、测试名消失或暂时没有人执行而标成不适用。

### 5.3 冻结、差额与修复

- 候选以各仓的完整提交清单为准。分别核源和锁、测试定义和输入摘要、工具及目标、功能开关、二进制、相关服务与消费版本。W1～W3 凭同一候选清单工作，允许先跑同版稳定子集。后到的合入变更单列增量，不能按日期拼接不同候选。
- 工作表状态仅用于平台结果。`待验 / 受阻 / 失败 / 通过 / 已批准不适用` 互斥，原始 SKIP、ignored 和零发现保留原因。已记录的旧版未通过等历史不覆盖本次状态。每个必验键须有最终通过证据，例外须有既有适用范围或明确决定。无来源键的结果单列调查。
- 复用前列实际差异及不影响的理由。纯文档重放的提交号不同也要核对执行输入。生产代码、运行库、工具、锁、注册条件、预期或消费者变了，先作废受影响记录，再让对应 W 线补验。改动波及多个领域时重验并集。D0 回执与原请求绑定不改写，跨版等价另附证据。
- 每个失败记录最小输入、期望和实际、环境、责任仓、修复提交、受影响旧正例和回退。归档来源不重开。修复经责任仓独立流程合入后更新候选，保留首次失败和重放。W 分案已归档时由本案复核新增差额并关联对应验证人；如需原验收范围外的专项，由责任仓另行立项。不得把已知必验失败改记为未来债务后放行。

### 5.4 签收方式

用本案专属材料区保存可复算的逐行表。按来源核集合差，终态数量应与唯一来源键数一致。先列所有未闭项与建议维持的版本，再出具结论。W4 可记录阶段状态，只有全部有效项通过、排除有据、回退可用、独立复审通过后才可签对应平台。两份分项结论齐全后才可整体通过。冻结后新变更若影响已签范围，S5d 先补差再接受，不改历史结论。

### 规范增量

本案验证现有承诺，计划不改产品、公开接口或既有规范。本期检查和判定写入 §9，复审核实无合同变化时 SD 为空。若发现产品问题，保留失败并交责任仓处理，修复按采用版本回验。归档只更新 W 路线的结论、证据位置和未签边界。

## 6. 测试设计

以下为拟执行检查。示例使用 PowerShell 7。先核位置、采用版本与工具，失败保留退出码和首个差异，不执行来自清单的任意命令。Windows 不运行 Linux/WSL。

从每个责任仓的实际检出运行以下只读命令。`$Base` 与 `$Candidate` 是该仓已确认的完整提交。检查是否存在分叉、变基或合并，必要时补逐文件输入与依赖对照。

```powershell
git rev-parse --verify "$Base^{commit}"
git rev-parse --verify "$Candidate^{commit}"
git diff --name-status $Base $Candidate
git log --oneline "$Base..$Candidate"
git ls-tree -r --name-only $Candidate -- docs/plans
git grep -n -E '里程碑双端交接|Windows 集中验收交接|1394-r02|1395-r01|UI-275-win-r01|UI-275-aunix-r01|W3b' $Candidate -- docs/plans
```

grep 无结果时回查变更文件和归档记录。T-04 将冻结范围与实际报告分别投影为 UTF-8 CSV，至少含 `key,owner,candidate,status,evidence`。以下两项仅作结构预检，还要逐项核结果真实性、版本、已批准例外和缺失行。

```powershell
$expected = @(Import-Csv "$P/expected.csv")
$actual = @(Import-Csv "$P/actual.csv")
if (!$expected.Count -or !$actual.Count) { throw 'empty inventory' }
$expected | Group-Object key -CaseSensitive | Where-Object Count -ne 1
$actual | Group-Object key -CaseSensitive | Where-Object Count -ne 1
Compare-Object @($expected.key) @($actual.key) -CaseSensitive
```

| ID | 输入与执行 | 独立预期或反控 |
|---|---|---|
| V-01 | 范围抽查 | 从 Git 反查一项无模板旧案、一个跨仓和一个单仓变更。漏 1394-r02、同编号合并或同数换键均须暴露 |
| V-02 | 候选变更 | 只改变一个依赖锁或 UI gitlink，必须撤销对应证据。输入未变的独立路径可有据复用 |
| V-03 | 错件与重复 | 复制结果替代另一个来源、篡改目标或用原请求的旧 SHA，必须被拒。多来源共享一次真实测试可追溯 |
| V-04 | 反例与未闭状态 | 零执行、缺回执、缺 GUI、未解释 SKIP、无依据排除及未关闭首败都不能得到通过 |
| V-05 | 修复重验 | 在副本模拟首败、修复、重验串联，原始首败不消失。实际失败必须用真实采用提交复验 |
| V-06 | 签收与回退 | W1、W2、W3a、W3b 各取一项复核。将来宾记录换成 SSH、Windows 或旧候选，漏掉 OS-102 V-09、以 L1/L2 代 x64、删除 H4 或只交 H3，均不得通过 |

### 集中验收交接

T-03 先分发候选和各线责任，保留原 271 键分派快照和后续 274 键增量，按原键和输入对应，新增差额单列。T-06 仅在 W1、W2、W3a、W3b 与 H4 对齐后签 x86-64 范围。B07-A 只收 H3 最小包复验，M3 安装机、J03、S5d 均非前置。

按 [分平台交接表](../design/strategy/v06-m3-m35-execution.md#handoff) 复算适用键 **1413-W、B07-W、B07-A、B08-W、B08-A、B09-W、B09-A、S5b-W、S5b-A**，只引用对应阶段的原始结果，归入既有分母。

记录来源提交、工具和包、系统/架构、预期、实际、失败重放及负责人。移交时状态为待核，已有同版证据核实后可复用。原始分母、排除依据和未执行项单列。缺件、零执行、其他架构通过均不能抵扣。

## 7. 验收标准

| ID | 阶段 | 关闭条件 |
|---|---|---|
| AC-01 | work | V-01 范围闭合，每项有依据、责任和明确目标，历史漏项已追到。 |
| AC-02 | work | V-02、03 版本映射、差额和重复控制有效，执行量未虚增。 |
| AC-03 | work | V-04、05 所有必验通过，未决为零，例外有审核与范围，首败可追。 |
| AC-04 | work | V-06 W1、W2、W3a、W3b（含 V-09）及现场 H4 结论与最终版本对应，回退和 S5d 接收清单可验证。核 §6 集中验收交接项及其适用范围。 |
| AC-05 | review | 独立复审全部工作条件，核原件、覆盖、反控、失败与重放，排除同数换项、假通过及过期证据。 |
| AC-06 | merge | 冻结采用版本的必要并集已验，结论和未覆盖边界已交 [S5d](../design/strategy/v06-m35-delivery-roadmap.md#later)，复核变更及回退依据，完成归档和本案清理。 |

**集中验收通过条件**　上述本案适用项逐项有可复算的同版通过证据或明确范围裁定。首败需具名修复和重验。独立复审确认无漏项后方可归档或签收。

## 8. 执行步骤

- [x] T-01 · work · 独立于 W1～W3，建立基点、仓库清单和历史风险，标出 1394-r02。V-01，AC-01。
- [x] T-02 · work · 接 T-01，建立唯一来源键和 W1～W3 责任分配，交分线复核，未交项保留。V-01、03，AC-01。
- [x]] T-03 · work · 接 T-02。与各线确定冻结候选和新版本增量规则，登记依赖与回退。V-02，AC-02。同步核本案集中验收交接项。
- [x]] T-04 · work · 接 T-03。先在副本做去重、缺件和版本变异，分批汇入 W 线真实结果。V-02～04，AC-02、03。
- [x]] T-05 · work · 接 T-04，逐个交办首败和未闭项，复核修复、旧正例及下游差额。无真实失败时仅用标明的反控证明程序有效。V-05，AC-03。
- [x]] T-06 · work · 接 T-05 和 W1、W2、W3a、W3b 正式结果及 OS-102 的 V-09、现场 H4。核最终候选、排除、回退、计数和 S5d 交接，形成待审结论。V-06，AC-04。
- [x]] T-07 · review · 接所有 work 项。独立复核 AC-01～04、V-01～06，抽查一次真实原始结果和一项变异拒绝，核来源、遗漏、警告及规范影响。记录提交和结论。AC-05。
- [x] T-08 · merge · 接独立复审通过。核冻结后差额并重跑受影响项，写 §9、更新路线和归档链接，登记接收范围。按本仓守卫核本案材料与工作树清理，未闭项不得冒签。AC-06。

## 9. 复审记录

### 修订前记录（以下旧排期按本节末尾的修订执行）

2026-12-19 · stage: new · PLAN-1401 r1 · outcome: pass · next: work（T-01）。用户已批准 M3.5 Windows 集中验收，依据 Design 83 §1.1.1 与联合路线 r13。只做过立项静态核查，所有平台实跑与签收均待执行。

**首批待核来源**　下表用于 T-01 查漏，尚未开始验收。T-02 起按 §5.2 展开到检查项并补齐真实采用版本。各项没有结果以前均不计通过。

| 来源与追溯入口 | 分工 | 当前边界 |
|---|---|---|
| Lang-1394，`1394-r02`，采用 `6f30838737` | W1 核三组实际用例和重建身份 | Spark 已归档。旧 r01 不计，Windows 待验 |
| Lang-1395，归档 `47dd36408`，采用 `fc36279d18` | W1 核可移植用例与 Windows 路径，W2 查原生消费 | Spark 已归档。按原案确认 `1395-r01` 是否有替代，Windows 待验 |
| Lang-1385、1390、1391、1398 | W2 按实际采用版本核目标选择、缓存、原有 PE、Win64 与 FFI，OS-102 核 ELF 和 SysV | 高风险样本可早验。现有原案结果先核能否复用 |
| UI-275，归档 `3a1eeb0d` | W3a 核 `52902e76` 和原生 100% 缺口。W3b 核来宾六窗，补物理鼠标及受影响差额 | 控件调用与物理指针分开，另核 UI-277 与 OS-101 |
| Lang-1397、OS-100 | 1397 核双端独立制备。OS-100 核 H1～H3、OS-102 核 H4 | H3 仅表明候选就绪。缺 H4 不签发行采用，不重开已归档来源 |

签收记录按候选列各仓 SHA、四项 W 的采用提交、来源键总数、必验/通过/排除/待验/受阻/失败、未闭差异、早验复用项、真实重跑范围、最后可用版本、恢复命令及审核结论。未到实际签收时不得预填通过。

2026-12-19 · stage: new · PLAN-1401 r2 · 用户批准按操作环境拆分 W3。W4 同时收 W3a 和 W3b，分别结算 Windows 本机及 Aunix GUI。 此处只调整交付与验收范围，未新增实测结论。

2026-12-19 · stage: new · PLAN-1401 r3 · outcome: pass · next: work / T-01。按用户批准的 M3.5 路线 r16 修订。本期总账接收两端。L1、L2 独立核适用性，不能抵扣 x64。 保留原状态、已验范围与历史记录。此处只评审计划，不计产品实测。

### 2026-12-19 · work · r3 · 第一轮范围准备

Windows 已接手 T-01、T-02。专树 `D:/autostack/.wt/lang-1401/auto-lang` 的 `plan-1401-dev` 基面与执行提交均为 `9b8f5026f500e4327281b604b7217e746f0b25af`。本轮材料区为 `D:/autostack/plan-artifacts/plan-1401/auto-lang/r01/`，由 W4 管理。主检出只记本案，保留其他在途工作树。下文只核已提交对象和交接记录，未签任何产品或平台。

#### T-01 · 采用边界与已知风险

`W4-r01` 是分线早验对照点。按 §6 从 Git 原字节取证，另跑 `git merge-base --is-ancestor`、`git diff --name-status <基点> <候选> -- . ':!docs/'` 和同范围 `git log`。摘要为 Git blob 内容的 SHA-256，表内锁只列前 16 位。没有跨仓同版总签记录，分别采用最近相关实测或首次采用记录。下表差额为非 docs 文件数。

| 仓 | 本轮完整提交 | 锁摘要 | 对照起点与差额 |
|---|---|---|---|
| auto-lang | `9b8f5026f500e4327281b604b7217e746f0b25af` | `f5eecabe5c876438` | 1376 实测 `9dc0f8c675` 起 74，D2 起 38，D3 起 28 |
| auto-ui | `e5df9779214831673e3acb0bbc6b298e5e7b645f` | `af65e4d8f71a549c` | `3c249287` 起 64，D5 Windows 候选 `eda3559a` 起 4，复审 `e080cbf4` 起 0 |
| auto-os | `5b82222d965a369ebbf27f53a517cd2f1ded22dc` | `ddd550a636812947` | OS-099 `0d30af3` 起 4，涉及锁、desktop 配置、ace_host 和 linux_pkg |
| auto-man | `664b9adc64e0fd4661a1d76222cf9c3a53658d07` | `4bc373caa1cb443e` | UI-275 的 `80527ac` 起 5，安装服务、provider 和测试 |
| auto-os-distro | `1097f41c9e59e8c49e41d030a8c1f87c7cd2d1ee` | flake.lock `aef717f9cd42bf03` | D02 `afe986f` 起 0，x86_64-linux，未见 H3 专用桌面产物 |

UI-275 依赖 auto-web `10db13179af1f1cf35ba9f5ca7d05bd9e37082f0`、auto-down `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9` 不变。Lang 从 `2a482ac023`、Man 从 `80527ac` 换版，重核共享消费。另取 auto-musk `c26a47ca17d6ddd4373a49be42bfc1c70b264d7c`、jade-edit `52fc8fdee6efbda1fdf6747f32441fc96acaef8b`，组合以 OS gitlink 为准。主检出的 UI 锁与工程改动、Lang 和 Man 未提交内容、OS 子仓偏移均未拿来作候选。

- 历史重排要逐项对照。1376 实测 `9dc0f8c675` 和旧合入 `9b0293f67a` 均可取但非当前祖先，现史合入 `6a9ef521fc`，现史同题 `3601c359a8` 相比原实测仍差 23 项非 docs 文件。S1a～d 的旧 `22fa63717/419e35588/76526aa08/98ce0f066` 本地不可解析，现史按 `43ed141b0a/dff4ae5f93/6fae650998/6ae6ff3bc1` 核入口。UI-271、266、276 的旧 `bb2be5ac/796a434e/900de348/c1eb2d36` 不可解析，取现史 `6370e495/cb9c1296/550a70ed/dc165c73` 追查，均未断言历史等价。
- 反查额外变更。W1 收 `068e196a72` 语法覆盖、`8eb1a4e83e/ebac51a10a` A2R worker 与 `4d39dd56b5/63068839be` 预期摘要。W2 收 `58a625210a` 异步 FFI、`9574495633` Gen1 fmod、`8afa3946d3/57502d383d` 诊断与陷阱，保留 D-1385-01 的 COFF .bss 和 D-1385-02 的 case 计时问题。W3 分收 UI `3eed2834/02095771` 验包、OS `063396e/ec6e9eb` 启动前拒绝和 Man `8f95114/e5925e5/664b9ad` 安装恢复。AGE 独立工程和同号水面效果不充当 Counter、Notes 或启动器证据。
- C01 `84604e5f` 至本轮 OS 的 `apps.manifest`、`.gitmodules`、`apps/` 零差异。29 个唯一入口含 25 个 gitlink、3 个外部入口和 1 个本仓 syslog。AutoJade 两入口合为一个产品，共 28 产品。首发仍为 Notes、Explorer、Term、Launcher、OS Config，Counter 单列。25 个 pin 在独立仓均可解析。OS 工作区 16 个子仓偏移，独立仓 8 个 HEAD 不同，其中 Calendar、Charts、Get、OS Config、Reader、Scape 有非 docs 差异。Notes pin `78d2b4a77a` 与独立 `70cc02828c` 树同为 `d481fac5b1`，子检出 `938760ee7b` 不同。Launcher 子检出 `92ff75c332` 不能解析 pin `7d20c1e886`，在独立仓比较两者差 `src/front/app.at` 和 `tests/ace_acceptance.py`。
- **未闭首红**　UI-278 T-05 在 OS `5b82222d` 执行 `python -B scripts/verify-app-links.py --root "$PWD" --metadata-only` 拒绝 auto-get。W4 复核该提交 `.gitmodules` 的 `git@github.com:auto-stack/auto-get.git` 不匹配脚本的 HTTPS 全串规则。保留原失败，交 auto-os 核已采用配置与校验契约，修复后同版重放原命令、pin 与正常项。静态数量对账不冲销该项，OS-101 待交。

#### T-02 · 交各线复核的来源表

按 r16 和三个仓的归档、在途文件并集复算。S/X/D/L 为 25/5/8/2 共 40 单元，其中 30 已立项，21 已归档，2 执行中，7 草案。X4 在 30 个单元内保留两份文件，故已立来源文件 31 份。另 5 个 W 案只负责验收，不能反复计入来源。待立的 S2e、S3d/e、S4b/c、S5b/c/d、D4、D7 已留分工，交付后按正式文件和实际接口增键。S5d 收 W4，不倒挂等待。

| 来源 | 拆分与接收 |
|---|---|
| S0a/b、S1a～d、X0/X1、D0/D1/D6 | W1 核宿主工具、分组、AV/A2R 和标准库。W2 核目标、DLL，OS-102 核 x64 实际消费。D0 的 175、D1 的 173 组、D6 的 `8c61504fa5` 语法 180 仅作原始边界 |
| D2、D3 | W1 接 `1394-r02@6f30838737` 的 syntax、semantics、lowering（历史 180/308/12），拒旧 r01。D3 只找到 `1395-r01@2284aa151f`，采用 `fc36279d18`。W1 接 ace-aac、ace-aac-frontend、ace-aac-incremental，Windows 重核路径排除。W2 接涉及 1046、1047 预制和 CT 的 ace-aac-syntax，另接 Host、Bridge、Gen1 及语言 parity |
| S3a～c、S4a、S4d | W2 接 1385 早验、1390/91 采用后 PE 与缓存、1398 同源七参和库回收。OS-102 V-09 接旧 ELF/1040 与 GNU SysV 的 GP6/7、FP8/9、零调用拒绝。1397 制备 `619b02003a` 及离线 `b7d870065` 仍归原案，W1 只核旧入口，OS-102 另核双包全批与语言 H4 |
| S2a～d、X2～4、D5 | W3a 接 Windows 真窗与旧包入口，W3b 接 SDK、收件和实际独立窗/RQ。X4 精确取 UI-266 和 `276-m35-spark-notes-a2r-package-and-os-launch.md`。D5 `UI-275-win-r01@52902e76` 原生 175% 与 96 DPI 兼容共 15 窗。W3a-278-r01 预约 T-02 后独占原生 168/96 DPI，串行 T-03、04、06，未改桌面。W3b `UI-275-aunix-r01` 为索引，6 窗仍缺物理指针，A/B/A 点击再上键分别 012/023/012 |
| S4e、S5a | W3a 核启动、安装和 Windows 适用性。OS-102 接 H3 非图形与现场 H4，Counter/真实 Notes × independent/rq × 菜单/CLI 共八格及失败保旧。C01 各入口保留 Windows、来宾 CLI、来宾 GUI 三项适用性。缺服务或证据保持未闭 |
| L1、L2 | W3a 审 UI-279 的宿主 X11 嵌套 Weston，W3b 审 OS-103 的独立 ARM64 来宾。均只核目标与共享触面，不折抵 x64，也未预签排除 |

首轮 202 个检查键，按 §5.2 的仓、完整来源名或提交、接口、目标与检查名展开，版本单列。第一版 W1/W2 为 28/17，双方复核后只调整 ace-aac-syntax。当前 W1/W2/W3a/W3b 分别为 **27/18/52/105**。Windows 96、Aunix CLI 51、ABI 3、Wayland 50、L1/L2 适用性 2。检查键包含适用性与交接预留，不能换算成已执行测试数。W3b 另列扩展键的产品、入口与模式。分线只取所领行，真实结果由各案 §9 交回，按候选、目标、测试身份与输入去重。

#### T-03 · 未冻结，继续接收增量

增量 01 为 `a2edf5ab2eccd026f74c97ac9b66ee6b91dd47f7`。对预查点仅改 `crates/auto-ape/src/` 六文件（+706/−12），锁和固定组配置未变。已单列 W1 的 `auto-ape` 与 `ace-ape` 两键，核 compiler.dialect/v1、权限边界与存储，不挪用早验。后续交付每次另立候选，逐仓比较锁、工具、用例清单、输入、功能、服务、gitlink、安装件及实际装载身份。只使受影响来源和消费者失效，复用须列等价证据。保留首败和重放。

当前仍缺 Spark 最终联合提交与配置、1390/91/98 交付、UI-277 与 OS-101 实际消费清单、OS-100 H3 包装及相关 SDK、外部摘要和两代输入。W4 不等待 H4 才冻结。遇失配保持原版，语言按原锁和预制恢复 `cargo t <组>`，Native 用 Win64 原入口和隔离空缓存重建，应用在隔离副本按 A → 坏 B 保 A → 有效 B → A 并重开数据。发行回退还须核 H3 指定的真实代际。未收齐前无最终候选，不启用默认切换。

#### 可复算记录

`$P` 取本轮 r01。在专树运行 `python -I -B "$P/w4_keys.py" prepare stage02` 和 `python -I -B "$P/w4_keys.py" verify stage02`，均 exit 0。重建使用新轮次目录。Git 取件覆盖原始提交、文件变更、锁与配置、计划目录、25 pin 和入口。按路线代号展开目标、按提交反查额外消费者，比较分线并集与唯一键集。第一版 `w4.py` 的 stage01 已由 stage02 取代，分派差异见上。仅静态核账，无产品构建、Linux/WSL、窗口实测或新增仓内用例，无构建等待。

| 阶段 | 取件与盘点 | 展开 | 静态核查 | 准备与核查命令墙钟 |
|---|---:|---:|---:|---:|
| stage01 | 4.815410s | 1.873694s | 12/12，0.015159s | 6.803940s + 0.123084s |
| stage02 | 5.100517s | 1.958963s | 12/12，0.015084s | 7.185023s + 0.131759s |

stage02 的原件和重排恢复均通过。漏 r02、同数换 r01、同号 AGE、改 UI 锁、改 Notes pin、复制替行、错来源提交、错 owner、H4 换 CLI、旧候选均拒绝。各次副本建立至释放为 0.000780～0.000912s，范围检查脚本含启动低于 10s。此处 V-01～03 只验证清单敏感性，T-04 还需独立核真实结果和执行去重。材料保留待复审，清理未执行。

`stage02/` 的 `refs.json` SHA-256 为 `455c877ff428df644b7bdde19cd78a31e45ef86ea231c83e3a9933214dfbad56`，`scope.csv` 为 `6bd521c36cb3e015921baadba27cdb3ecd846df3eb4adaced0a8736eb57d1eda`，`expected.csv` 为 `b15fd0341963a2c2f05598d27749b883a4982b1a8902b526b8b5205d08d94672`。分派文件按 W1、W2、W3a、W3b 命名，原始范围与首红分别保存在 expected 和 incidents，未伪造 actual 或签收。下一步为 T-03 同版冻结。

另以 Python 标准库核主计划状态、8 项步骤、10 个文件链接和上述三个完整摘要，逐键比较 stage01/02，确认 202 键集合相同且只有 ace-aac-syntax 从 W1 转 W2。`git diff --check` 与专树身份复核通过，总计 0.670737s。

#### 分线接收与阻断

1399、1400 已接收 stage02 的 27、18 键。UI-278 预查提交 `14cd7cdc6525ec618fccfac806fb326aba1816a2`，OS-100/102 交接提交 `db9fedeb391afe747043c36ef15f841e31064ada`，均仅更新计划或债务。OS-100 已交 Windows H1 输入，待 Spark 复核与 H2。OS-102 已交 T-01 来源，待 V-09 与现场。UI 和 OS 两处均复现 auto-get 元数据拒绝，合为同一个 [OS102-APP-LINKS](../../../auto-os/docs/plans/DEBTS.md#os102-app-links)，另核历史 23 个 pin 换版和 auto-kanban 退役。等待正式修复与重验。上述进度不改变预查点，也不视为正式签收。

#### T-03 增量 02 · S4d 已落主

原 202 键保留。接 [1397 归档 §9 T-10 与 T-11](archive/1397-m35-spark-aunix-language-bundle.md)，合入 `c8685fa3f041c56c7cb93ce065fccd11283600ad`，本次复核点 `404d6124870a343399e8bc5dfc566ee03f53f789`。较增量 01 仅新增或修改 14 个非文档文件，含 3 处 Rust 与 11 个脚本/检查。S4d 新交 `1397-W1-AV/Windows-native/ace-av`、`1397-W2-Native/Windows-native/ace-native`，与原制备入口和两个来宾键分列。完整键沿用 §5.2 的 M3.5/auto-lang/1397-m35-spark-aunix-language-bundle.md 前缀。S4d 含上述五个来源，本期 40 单元不变。归档数在本轮由 21 变 22。

Windows 历史实跑点 `619b02003a1c4a6ca47790bdbdf8ac9e92772d0f` 并非复核点祖先。首次祖先检查 exit 1，共同基面 `b724004c3c`。改按两端树比较，13 个非文档差异为 6 个 auto-ape 文件、7 个交付/对账工具及测试。Cargo.lock、.cargo、.config、fixed-tests.py、prepare_tools.py、组表、crates/av、av-core、native 和 tests 未变。未确认其余依赖、工具和最终候选一致前不签复用。

原案记录的 Windows 证据只作历史引用。本轮未执行这些组。原准备 737.550s，首跑 266.790s 退出 1，Native 556/556，AV 2623/2624。stdlib_matrix_audit_1235 的零 OS 体积检查耗时 14.839s 超原 10s，隔离 5.202s。原预制、4 线程全组重跑 353.266s 通过，Native 发现 578、执行 556、性能过滤 20、ignore 2，AV 发现 2659、执行 2624、性能过滤 34、ignore 1，原项 1.005s。两组 child_validation.valid 与总 gate 均真，结果 SHA-256 `e60c5cd4657e0438315b7a2251c27caf775bd410fb212877880dcfe70401639c`。两份交接共享这一次重跑，后续不重复累计。来宾仅交 OS-102 核覆盖差异。

在专树复制 stage02 的范围和分线行，仅更新 S4d 来源、阶段、交接与目标，读回逐键比对原 202 键保留，恰增上述两键。0.1454s，`r01/delta02/expected.csv` SHA-256 `62bad1bf4ba13a2f0f7dd91b1d36e6ef4142b02778148af013d2ae971537b46d`，scope 为 `a5b4a6f14e86801185aa65333b121b02e15b944a999059b8f9231123cd19ac70`。现 **204 键**，W1/W2/W3a/W3b 为 28/19/52/105。其余来源仍取原版本，整表未冻结。

#### T-03 增量 03 · 前端与锁变更

继 `f1d970662b` 的文档收尾后，`6a85db0f007d4e94d3cd861c902af11bb0a09331` 合入 27 个非文档文件，+3594/−2355。新增 ace-source-ast 为默认依赖，ace-frontend-autoparser 及 autoparser-frontend、autoparser-shadow-diff 两开关默认关闭。涉及 AST、HIR、CST 投影、解析、文法和诊断。组表没变，但 Cargo.lock 已变为 `4e042e32a77ecfbf4f73d5f2dab9324fc5bd35fb6fac0c73c8e47f6dbbd929d1`。1394/1395 请求、原 AV/Native 收据及 UI-275 只能证明各自原版。冻结时核启用的实际特性、工具与输入，重跑受影响路径。回退以 f1d970662b 和同版锁、工具及消费件为一套，未做实际切换。

保留 delta02 的 204 行原件，按提交与 ace-source-ast 接口增六行。W1 两项覆盖语法、源、语义、降层及 AV/A2R/AAC 的值、失败阶段和缓存。W2 核原生 COFF/PE，W3a 核 Counter 事件和 UI 锁，W3b 分核 V-09 与现场包装差额。首轮生成查错分类名，实际 category 为 GUI，目标为 Aunix-x64-Wayland，修正后 0.0654s 复核全部唯一键与旧行，未减项。`r01/delta03/expected.csv` SHA-256 `e89a6899d69a8c1e25840748e43340298dfa083fcb8222c6527fd4b99d114134`。保留 delta02 的 40 单元范围，本轮 **210 键**，W1/W2/W3a/W3b 为 **30/20/53/107**。本轮截至该提交，后到变化继续按 T-03 增量核对。

#### T-03 增量 03 · W1、W2 的早验回报

2026-12-19。仍沿用 210 键，未改变冻结身份或选组。见 [1399 T-04](archive/1399-m35-windows-language-aac-acceptance.md) 的 1395-r01，原实施版 `2284aa151f` 的 ace-aac / ace-aac-frontend / ace-aac-incremental 分别 28/28、4/4、22/22，收据摘要 `c606584818d5978caffad5539814a76c76bca6aad58c2c702a881923b84a394c`，另验恢复 3→4→3。冻结时按上段所述 AST、锁和实际消费者核重验范围。

[1400 T-02～04](archive/1400-m35-windows-native-abi-acceptance.md) 在 `404d612487` 具名 33/33，含 Win64 缓存及 PE。七参和 16 字结果正确。另有 7 次失败断言归并为 [D-1400-01、02](KNOWN-DEBT-AND-RISKS.md)，C DLL 成功路径未释放且缺 DLL 的错误分类不符。阻断 W2 的 DLL 验收与最终签收，待 AV 责任方和 1398 跟进，在实际采用版复测。未将该轮计作完整 Native、AV、ABI 组，未代签原生 AAC、1398 后续交付或新版候选。

#### T-03 增量 04 · 1390 与 018 T-01～04

2026-12-20。auto-lang 的 6a85db0f00 与 `6de0a9ac6a1d2a15828aff71d2506b64ac919d00` 分叉于 7e5e024622，按两端实树核 48 个非文档文件 +10465/−444。经 7f417b06d8 分拆，8 个为 S3b，40 个为前端。锁、scripts、.config 与 .cargo 未变。修复 1402 尚在独立专树，另按实际落地登记。

- 对照 [1390 §9](archive/1390-m35-ac-aarch64-object-emission.md)，实际交付 993cb35f220d9b80fcd5232496344c99254f3033，归档 d33b8860b1，收尾 8b075d621f。保留 object 的 Win64 和 Aunix 两键，更新为已交付待补验。W2 增 1390-W2 三键，冻结时核 ace-native、case-ac-language-parity 和含预制的 ace-av。查 WindowsFastcall、8664、SDK、冷暖缓存与错件拒绝，按实际执行去重。W3b 增 1390-A-ELF 的 elf03_twin，需 x64 来宾真跑、静态无未定义、退出 7、twin 加 LF、空 stderr 和污染恢复。Windows 孪生 PE 不代签。
- 018 的 0091bfbdaa、00bea2bbb7、099771ea5e、a9f2dd391a、6de0a9ac6a 合并成一组前端差额。核心默认路径也嵌入 auto-source.at 和配置语法。W1 增两键核声明、表达式、诊断和语义缓存。W2 增一键核同版语法的 Gen1 和 PE。W3a 增一键核配置、UI 与 Counter。W3b 增两键核 CLI 与 Wayland 实际包。若前端默认特性再变则重核消费路径。
- 1401 专树内用 Python csv 及 git show/diff 复核原件并生成 `r01/delta04`，1.0457533s。40 个来源单元、41 行（X4 两行）。原 210 键全保留，新增 10 键，W1/W2/W3a/W3b 为 32/24/54/110，合计 **220**。scope.csv 与 expected.csv SHA-256 分别为 `b53efe1864710a0f30bd54aba098e7deccbf309f5abb98a8647137cbb67d17d3`、`b9b3635c29bbd5f5570ac563284cab41feaf32415224c12bc482879b805792f6`。仅更新本仓交接，外仓状态仍取旧快照。无签收和产品执行。
- 另读 OS-100 的 62c0297，H3 已交，待 S 交叉核验和冻结。W3b 仍需 OS-102 的真实 V-09 与 H4。

#### W2 接收增量 05 · 2026-12-20

07:50 后按 32913f2c1b 复核默认前端。并行工作更新了同名 delta05，拟追加变更前核验摘要不符，停止写入，先前 228 键草稿废弃。以 W4 在 08:11 生成的 226 键清单为准。原 220 键全保留，W1/W2/W3a/W3b 的分线键集合分别 34/25/55/112，expected.csv SHA-256 为 `df97a80c3bee6cc59b6c082e6f70de3064fad83c6d454e9e979f10574bb914b7`。读取三份计划、分线表和逐键复核 0.020021s。W2 接默认前端 Native、PE、AAC 原生与 CT，另将 1402 与 1414 的修复按来源交给 W4，不将分派数计入实跑。

#### T-03 增量 05 · 018 T-06 默认切换与 PLAN-1414（D-1400-03 关闭）

2026-12-20。基面推进至 `6be234d5c02e4063967354cc453dce6059fee7cc`（含 `32913f2c1b` PLAN-018 T-06 `default = ["autoparser-frontend"]` 及 `e3d1807ad1` / [PLAN-1414](archive/1414-aac-ct-driver-paged-sync.md) 关闭 [D-1400-03](KNOWN-DEBT-AND-RISKS.md)）。`Cargo.lock`（`4e042e32…`）与组表（`2f9da792…`）未变。`PLAN-1402` 尚未合入主线，仍独立追踪。回退默认前端：`--no-default-features` 或 tag `pre-autoparser-default`（`d29d7d9e69`）/ `6de0a9ac6a`。

`r01/delta05/` 在保留 `delta04` 全部 220 键原样的基础上新增 6 键（W1 2、W2 1、W3a 1、W3b 2），合计 **226 唯一键**（W1/W2/W3a/W3b = **34/25/55/112**），40 单元范围不变。
- `scope.csv`（10,736 B）：`b53efe1864710a0f30bd54aba098e7deccbf309f5abb98a8647137cbb67d17d3`
- `expected.csv`（159,400 B）：`df97a80c3bee6cc59b6c082e6f70de3064fad83c6d454e9e979f10574bb914b7`
- 分线切片：`W1.csv` `c5727ab1ac9f7276ef3ad610c09eae5fb587a1132128ee258063861371537ebc`、`W2.csv` `255ec2109ee28a10453760afdb7499fdce31b912edd32fcc98b863b6d55e7698`、`W3a.csv` `2fb545b4127acc16e67b75d4c9d2c54e935f5f844248b00df3b135e2d5df02b6`、`W3b.csv` `af0a507a041af36ec4b86378defaad444634612e47d91cb5847e995bb7c1cba9`。

#### T-04 · 反控与 W1 首批汇入

- **副本反控**（`r01/delta05/verify_t04_controls.py`）：**11/11 通过**（0.006409s，`t04-controls.json` SHA-256 `3fb687e60c12c45bb974dcb462606632d6414ac04ba6eb2f949e06e4d0c4cdbe`），覆盖 V-02（改锁/旧提交拒收）、V-03（跨目标证据替换/重复键拒收）、V-04（零执行/未解释 SKIP/未批准 N/A/未闭首败拒收）、V-05（重放丢首败拒收/保留首败通过）、V-06（漏键拒收）。
- **W1 首批汇入**（`r01/delta05/actual-w1.csv`，SHA-256 `97b4b65579857648259391ff4bc4ea03ee81e925c2d917d5004951fbfca318a3`，候选 `6be234d5c0`）：**34 键中 33 通过、1 待验**（`1386` 交叉工具单测 `test_aunix_cross.py` 需 Linux `cc/gcc`，按 Windows 裁定留 Linux/Spark 确认）。详见 [1399 §9 T-05](archive/1399-m35-windows-language-aac-acceptance.md)。W2（25 键）、W3a（55 键）、W3b（112 键）与未冻结 Spark 交付项仍保持 `待验`。

#### T-03 增量 06 · Windows 修复候选与来源核对

2026-12-20。以 `bcaa0f266170dcbf9db6c824adb86a6dcd8f9955` 作早验候选。按 Git 读候选 Cargo.lock 和组表，SHA-256 分别为 `4e042e32a77ecfbf4f73d5f2dab9324fc5bd35fb6fac0c73c8e47f6dbbd929d1` 和 `2f9da79214a3ce067cbb3fb9e83559b7d4288b28cecb0d87813bddc824190eba`。W4 的清点树仍在 9b8f5026f5，未拿旧树的锁作凭证。T-03 尚未冻结。

- 在 1401 专树执行 `python -I -B "$P/delta06-build.py"`，0.245834s，exit 0。先验 delta05 的 expected、W2、actual-w1 摘要，再核 40 单元 41 行（X4 两行）及原 226 键和四份分线的全部字段、顺序。保留旧清单及原始提报。新增 10 个检查，合计 **236 唯一键，W1/W2/W3a/W3b 为 36/33/55/112**。r01/delta06/expected.csv SHA-256 `d9422fc4733951be9683972819b7459a2754b28d24da66c6325c3801a8bc0cd1`，W2.csv 为 `79bc4d391ee7c241e83412f78817c53c393b1f68fcde70604d411cb4d13abfe2`。
- 1402 的 AV 语义归 W1，DLL 最后释放和错件恢复各归 W2。1414 的 CT 与 Hosted 拆两键，原 018 行只交叉引用。1415 的语法及可移植消费归 W1，D-1400-04～07 四键归 W2。已登记的是来源，实跑去重。W3a Counter、W3b V-09 和 H4 依现有键核包与源的换版影响。
- 同树执行 `python -I -B "$P/delta06/verify_t04_controls.py"`，沿用 05 的控制，仅替换目录和候选。11/11，0.003940s，exit 0，t04-controls.json SHA-256 `46b323965ffaf200febd654ab589f75708f02ffef2feea170d9f4c2ed7011544`。仅副本反控。
- W1 历史 33 项通过的提报中，4d39dd56b5 和 63068839be 的 sha16 检查引用了 ace-aac 与 case-av-language-parity，未覆盖实际的 obligation_ledger 和 aac_baseline。两键撤回待验，按同候选 auto-test-cases 的具体用例再核。不得通过替换历史摘要消除原始差异。

#### 增量 06 · Windows 逐键早验与更正

2026-12-20。在 1401 专树运行 `python -I -B "$P/delta06-reconcile.py"`，0.2475135s，exit 0。核候选 `bcaa0f266170dcbf9db6c824adb86a6dcd8f9955`、实际锁、1415 归档版摘要、1400 r04 的来源终态及原始键。按既有控制核名单、负责人、候选、证据和实跑数。下列为 Windows 的早验表，共用实跑按引用回填，不汇总行内次数。

- [W2](archive/1400-m35-windows-native-abi-acceptance.md) 第一版 33 键中 29 通过、3 待验、1 受阻。actual-w2-early.csv SHA-256 `8eff852969d08e6582418ca0fa209b4585a44c636122786f1b5432f03768b9ae`。核独立的 1400 r04 bss4 实件后，再运行 `python -I -B "$P/delta06-bss.py"`，0.0146648s，exit 0，仅更新 1385 的 V-03 一键。**采用 actual-w2-early-v2.csv，29 通过、1 失败、3 待验**，SHA-256 `d56b9a5d270ab168161bc07eebd6d79c7350a0356bda295f8bcc9b7cbc9f9064`。语言缓存和双流通过，直接将 console 的未初始化节送入 A09 的额外检查仍失败。生产路径未采用该组合，D-1385-01 保留。1391 的启动、1398 的标量调用及库生命周期三个键仍待来源交付。
- [W1](archive/1399-m35-windows-language-aac-acceptance.md) 的 actual-w1-amendment.csv 仅覆盖两项 sha16 更正和两个新增键，3 通过、1 失败。SHA-256 `de45b0706637fc7fc4cf5188fc8d8b8dd33cc3501ccfe36504c751266a0fafea`。联同 05 的其余历史条目，34 项有早验证据，D-1399-01 失败，1386 交叉工具 1 项待专机确认。历史记录在冻结后按输入适用性复核。
- W3a 55、W3b 112 仍由 UI-278 与 OS-102 主验，不在上述实跑内。T-03 仍未冻结，未签 H4、S5d 或里程碑。

#### 增量 06 · W1 身份复验

[1416](archive/1416-aac-baseline-identity-reconciliation.md) 核准 1044 的五处输入，仅修改一份 TSV 的摘要和说明。按 `3167f093cf` 原始 results.json、原 43 键和两个身份模块的各九个终态，于 1401 专树在保留原表的前提下更正两条 sha16。r01/delta06/actual-w1-amendment-v2.csv SHA-256 `9922723a5bd5f42bef82b0a964621aa78471db56a828d289ad47c9655088c187`，生成核对 0.0229363s，四条均通过。其余两条仍显式保留原实测版本。W1 按历史来源 35 通过、1 待验，不冒签冻结结论。

#### T-03 · 2026-12-20 两端合并与原始键对照

共同基面 `6de0a9ac6a`。Windows 至 `25d0ae1ffa`，Spark 至 `05360e4636`。两个分支原先独立取号，按来源、文件名与提交识别。Spark 1403～1406 依次为 S4b、S3d、S4c、D4，1413 已留给 Spark 的 A2R 应用后端与标准库案。Windows 共用 1402 维持原号。

| Windows 旧号 | 合并后计划 | 核对提交 |
|---|---|---|
| 1403 | [1414 · CT 分页与 Hosted](archive/1414-aac-ct-driver-paged-sync.md) | `e3d1807ad1` |
| 1404 | [1415 · AAC 语法与准入](archive/1415-aac-windows-grammar-and-contract-parity.md) | `bcaa0f2661` |
| 1405 | [1416 · 1044 基线身份](archive/1416-aac-baseline-identity-reconciliation.md) | `3167f093cf` |
| 1406 | [1417 · Win64 COFF 恢复](archive/1417-win64-coff-uninitialized-section-restore.md) | 立项 `25d0ae1ffa`，实施 `7924b8b470` |

增量 06 的 236 个键及历史文件摘要维持原件。旧号 1403、1404 所在的 7 个键按上表对照，保留原始键，不重复计数。新增的 Spark 交付、共享锁与默认前端、DLL 校验和 COFF 修复均按实际采用提交复核。T-03 未冻结，W1、W2 早验和两份 W3 分派清单均不能代签新候选。

#### T-03 · 合并候选的 Windows 复核

保留两端提交历史，按 `52b6019a24` 重排，`5b9fd50dde` 合入 Spark。编号与工作树按上表对应。Windows 统一取号的入口为 `2951869e42`，Git Bash 临时主仓正常取号，模拟 Spark、非 master、关联树和锁占用均拒绝，5 项检查在 0.58 秒内完成。未在 Linux 或 WSL 上测试。独立复核按来源逐键重算增量 06，核对编号、链接、AV 加载路径、运行库挂接和文档摘要。以下仅为合并复核，保留 W4 分派表和进度。

- **AV 与 Win64。** 两端都已在绑定前持有库。保留 Spark 的后台持有、目标和身份校验，合法路径缺件报 `foreign.prepared`，非法路径及错摘要报 `foreign.artifact`。1398 在 MSVC 首次制备因 `dep.lib` 与 `dep1398.lib` 不同报 LNK1181。用同源库临时核对后，`46a5516558` 让 cl 以 `/Fe:dep1398.dll` 命名。全新目录编译 112.66 秒，制备 1.18 秒，`cargo test --locked --offline -p ace-av --features test-toolchain --test plan1398_dynamic_scalar -- --test-threads=1 --skip process_abi_matches_native` 编译及执行 235.34 秒，6/6，执行 0.30 秒。混合平台一项归专机。
- **运行库。** 首次准备在 `sched::is_initialized` 报 E0433。Spark 的 `11f9663ad9` 去掉了 Win32 模块声明。`3392fbaf0c` 恢复原条件，`cargo build --locked --offline -p ace-collections-runtime --profile runtime-dev --target x86_64-pc-windows-msvc` 4.64 秒通过，静态库与原生代码生成器的 15 个 `mn_coll_sched_*` 符号完全一致。首轮 AV 2521/2624，103 例均报运行库准备身份失配。以相同运行库和禁用编译器包装的测试环境复现，缺少 `RUSTUP_TOOLCHAIN` 时只读预检失败，指定 `stable-x86_64-pc-windows-msvc` 后三库均零构建复用。
- **文档身份。** Spark D4 交付更新设计 59 及 AAC 路线各一行。1044 的两个摘要分别为 `1345DE82F8F2A4FF`、`788A30D4072F37B0`，11/11 符合。首轮 auto-test-cases 38/43。核 `6d46f080fc` 和 Spark 1406 SD-03，仅新增 Linux 环境、argv 的边界说明。`fda1fc01fd` 把同一文件的 11 处旧摘要 `0bdca48cb49320e3` 更新为 `70c31be06f23f9e1`。985 共 162 行，29 份文件的 159 个引用全部匹配，另 3 行待验。按原 43 键重放 43/43，含 985 和 1044 各 9 项，准备 168.75 秒，运行 7.57 秒。

**同版重放**　`fda1fc01fd6d904cc6f25a10ecacc32d7236b744`，auto-down `48cd962fbd`。以相同工具链执行 `cargo t auto-test-cases ace-av ace-source ace-syntax ace-aac-frontend ace-aac-bridge --prepare-only --debug-tools` 后，按 1400 r04 的 Windows 方法验证 prepared.json，显式剔除同五项跨平台 AV 用例，调用固定组驱动执行。两轮名单逐条一致。准备 39.25 秒，命令 40.60 秒。执行命令 328.10 秒，两命令均 exit 0。各组发现与执行含子清理分别如下。

| 固定组 | 执行通过 | 原忽略 | 发现（秒） | 执行（秒） |
|---|---:|---:|---:|---:|
| auto-test-cases | 43 | 0 | 0.33 | 4.17 |
| ace-av | 2624 | 1 | 2.66 | 280.20 |
| ace-source | 1449 | 1 | 0.87 | 22.75 |
| ace-syntax | 180 | 0 | 0.87 | 3.91 |
| ace-aac-frontend | 4 | 0 | 0.31 | 5.80 |
| ace-aac-bridge | 12 | 0 | 0.36 | 0.70 |

合计 4312/4312，含 1125 的 10 项。六组子校验均有效，无漏跑或错误。Linux/WSL 按裁定归专机，正式性能未运行。首轮与重放 results.json 的 SHA-256 分别为 `be1b2cc7405e462ff7c3ecf68a164804bd880e6ee7000821f8385e9b36d46dac` 与 `83bfbf92b704b8cc641b61ea54f41e208b32c5fbee3f3e61e56a98b17ecb89ce`。编译保留原有告警，涉及未用项、运行库符号声明等。此后仅修订归档相对链接和本记录。

#### T-03 前置清点 · 合并版 delta08

2026-12-20。原路径及未冻结状态不变，专树从 `9b8f5026f5` 经 git pull --rebase origin master 快进到 `0f7dfb336c`。在 r01/delta08 新建独立表。原 delta06 的 236 键、增量 07 的 238 键完整保留，新增 33 键至 271，W1/W2/W3a/W3b 为 47/45/59/120。用文件名、原 SHA、落地 SHA 与正式编号共同区分 9 个旧号引用。7 个交接源保留原提交及合并后对应版本，不能从标题或编号相同推断身份。41 行范围表含 X4 两行，共 40 个单元，38 已归档，S5b 产品仍需汇总，S5d 在草案。1410 仅补消费者来源。[1421](archive/1421-windows-fixed-case-replay-and-timings.md) 驱动已独立归档，相关重放证据见[交付记录](../reports/plan-1421.md)。整轮首跑两项超时与隔离重放分别计，不能记作整轮首绿。

按 `python -I -B` 依次执行 build.py、audit.py、supplement.py，原件核对和 27/27 内存正反控通过，反控不计产品。原表 69 键保留 64 过、1 失败、4 待。将合并的六组和 1398 专项映射为 34 条引用，涉及 20 条来源。快照为 269 待验、2 项 COFF 受阻，冻结签收为 0。补记与修复复验单独回交，不改初版。expected.csv SHA-256 `d03b04f59d66147806ab1b16dab68225a0a490501d95f4cf4c11a8f2f9d5b72a`，manifest.json `b56cb344a4557b698e8c2a3bfde597811e95351947c6675a792dd1381ab23de8`，t04-controls.json `9a6b822beaaf0f0f2b7b8301e4ab2a60422e2d4d07ea81188c45ec01212bde16`，active-review.json `68c47f51a775b9ae767420995adc83370e79cb3a4c3896926aa2e47e1d6821cf`。另于 17:36 在 r01/push08 核对九仓远端跟踪引用和 25 个挂载版本。8 仓主线与跟踪引用一致，auto-lang 本地另有 1421 计划记录。25 个挂载均符合采用的 gitlink，15 个源仓 HEAD 与挂载一致。before-push.json SHA-256 `20ad38430c91b4e44b68881f89b0f4fdfb275113e9e3ad95ac059e3d660fc034`。W3a、W3b 候选与锁、OS-102 V-09、现场 H4 和回退仍待接收，不能以 Windows 结果签收外仓。

**修复回交**　[1417](archive/1417-win64-coff-uninitialized-section-restore.md) 已核首红原件及按键和 ID 恢复，十项损坏件拒绝成立。关闭 D-1385-01 对应的 1385 V-03 和 1417 恢复两处阻断，保留 delta08 原快照。按 [W2](archive/1400-m35-windows-native-abi-acceptance.md) 已核 1391 与 1398 的三个早验缺口，按 [W1](archive/1399-m35-windows-language-aac-acceptance.md) 收 1386 的 21 项宿主检查及 [1410](archive/1410-web-lib-list-terminal.md) 718/718。上述均为冻结前实测，不改变 T-03、外仓或里程碑签收状态。

**2026-12-20 · 排期核对**　[顺序 1 · Windows](../design/strategy/v06-m3-m35-execution.md#windows)。W4 现在先做 T-03 冻结和差额分派，纳入最新 UI、语言和 OS。四份正式分项和 H4 收齐后才能签。 S5b 由 OS-105 交分批差额，增量 08 的 271 键保留历史分配。 本次仅更新分工，未新增实测或签收。

#### T-03 增量 09 · W1 r04 与 W2 r07 汇入（2026-12-20）

专树从 `0f7dfb336c` 快进至 `17dfb1871f0c8c01dc70bd04340778cf7fd51466`。该版与 W1 r04 实测点 `5c9ce2ab25` 的非文档差异为 0，与 W2 r07 实测点 `00145dec1b` 只差 `a2r-std/src/{fs,env}.rs` 的测试代码。候选内 `Cargo.lock` 为 `5808a67e99459d7142c40ace3ca1022b62340841a8e63e108ccb2b872d611c40`，组表为 `2f9da79214a3ce067cbb3fb9e83559b7d4288b28cecb0d87813bddc824190eba`，与 W1 r04、W2 r07 记录一致。auto-lang 可取该版作冻结候选。外仓自 T-01 以来有变，未取得冻结输入：auto-ui 至 `fc1a162248`，109 个提交、1021 个非文档文件，含 `Cargo.lock`、编译器、方言和运行库；auto-os 至 `050f4388f3`，56 个提交、17 个非文档文件，含 `ace_host.rs`、`linux_pkg.rs` 和发布制备脚本；auto-man 至 `90e75da943`，仅文档。UI-278、OS-102 仍在 T-01。auto-os-distro 本机不存在，沿用 T-01 记录。**T-03 仍未冻结。**

在专树运行 `python -I -B "$P/delta09/ingest.py" --controls`，exit 0，0.183126s。脚本先核 delta08 的 W1、W2、expected 三份摘要，再核两份分项表的摘要：W1 `actual-w1-r04.csv` 为 `7c03535d14f08c9a350dded954353ff42a38ac2b922aa090ce8da88fb1133c1e`，W2 `actual-w2-r07.csv` 为 `308ae167e969ccbe0de883ec8b1cc0b9e25b11fc8083ebfd4462e42173b7b46b`。两表键集与 delta08 的 47、45 键逐一相同，无缺、无多、无重复。W1 每行锁摘要均等于候选锁。另按 §9 原记录的完整摘要核对 11 份 `results.json` 均相符，并逐组读终态、子校验、未执行表和错误表。

| 分线 | 通过 | 待验 | 说明 |
|---|---:|---:|---|
| W1 | 41 | 6 | 待验为 1386 交叉工具的 Linux 部分、1406 同版控制、1407 V1·V2 与 V3、1408 V-06、1409 手动回退 |
| W2 | 42 | 3 | 见下两条更正 |
| W3a | 0 | 59 | UI-278 未交 |
| W3b | 0 | 120 | OS-102 未交 V-09 与 H4 |

合计 271 键，83 通过、188 待验、0 受阻、0 失败。通过项的证据多数取自各自原版本，冻结后须按输入适用性重核。以上均为冻结前分项，不是签收。

**W4 重放 gen1 首红 · 2026-12-20 21:33（更新下文第 1 条）。** W2 未回交，W4 改用 W2 现成件自行重放：1400 专树 `target/debug/deps/gen1-f91ce85930bfeeaf.exe`（SHA-256 `83f4a44f571f44e3ea0de855bba8b580b3f91715542a1e792307c74c95cfbc81`，r07 那次构建）、材料区 `r07/gen1` 的制备件和 `r07/providers`，环境变量照 r07 的 `env.ps1`，命令为 `<exe> gen1_corpus_sweep_ac_native_probes --exact --test-threads=1 --nocapture`，输出落在本案材料区。只读使用，未构建、未改 1400 专树。**结果：`running 1 test`，FAILED，退出 101。** `gen1 corpus sweep: files=47 probes ran=28 skipped=126 failures=0 in 10.1766595s`，`tests/aac-gen1/tests/gen1.rs:632` 报 `exceeded the 10-second gate: 10.1768633s`。与 `next-run4` 的首红（10.9648s、同为 28 探针 0 失败）逐探针计数一致。单线程隔离下仍超门，不是并发造成；当时机器上另有两个 cargo/rustc 进程，10.18s 对 10s 门的余量很小，安静机器上的数字仍需 W2 补测。内容结果全对，失败只在时限。原件 `r01/delta09/gen1-replay/replay.log` SHA-256 `8435632671f45e511a521fcd4ac3857bc54ba8c0c723980771893b2cd7c14a50`，`replay.err` `2347f979ec6864f8fed8665b231044d01a73ff368c8011f4bc1d980fc232986b`。

总账据此更新：1395 `ace-aac-gen1`、1406-W2-native `原生 AAC、Hosted 与 Gen1 实链` 两键记为**失败**。现 W1 41 通过/6 待验，W2 42 通过/2 失败/1 待验，合计 83 通过、185 待验、2 失败、0 受阻。重跑 `ingest.py --controls`，exit 0，0.178852s，反控 6/6。`ingest.py` `8f808e3bfb42201eeadfed047fb080cc8f9012ff12b83fd4fcc5e533d3568618`，`ingest.json` `b577235fccd43ed890072999c2e28179db35176c9e388e8b2ae222ee104d4cf5`，`actual.csv` `3a0feeb3bc12cb0880790cbfe1478ace18fbfae884659b1b97f082fee0240153`（取代前一版）。下面汇入段的数字是重放前的快照，保留原文。

**W2 报告的两处更正（重放前快照）。**

1. **`gen1_corpus_sweep_ac_native_probes` 的首红没有有效重放。** `next-run4` 中 ace-aac-gen1 为 32/33，该项内部 10.97s 超原 10s 门。[W2 r07](archive/1400-m35-windows-native-abi-acceptance.md) 记为“单线程隔离重放通过”。W4 核原件：`iso.ps1` 的过滤条件写成 `gen1::gen1_corpus_sweep_ac_native_probes --exact`，而该函数是 `tests/aac-gen1/tests/gen1.rs` 的顶层函数，无模块前缀。`iso-sweep.log` 为 `running 0 tests … 15 filtered out`，SHA-256 `b8b2c52154ec2b47490f66385f2a638cb024d0b0979c94cfdf99f66620c91d9d`。重放退出 0 但零执行，按 V-04 不计通过。W4 将依赖该组的 1395 `ace-aac-gen1` 和 1406-W2-native `原生 AAC、Hosted 与 Gen1 实链` 两键从通过降为待验，保留原表。交 W2 用正确过滤 `gen1_corpus_sweep_ac_native_probes --exact` 在实测提交重放并留回执，不改时限。W4 未自行重放：1400 专树有未提交的 `source_publication.rs` 改动，制备件属于该树，当时另有 cargo 在运行。
2. **三个状态不在 §5.3 的五态内。** W2 原报“排除”一项、“范围核对”两项。W4 在合并表中把 1407 V4 的 B10 记为待验，等 Windows 不适用的批准依据；把 1408 V-06、1409 V-04 两键记为通过，因键的预期本身是范围与回退核对，证据前缀 `[原报…]` 保留原标签。原表未改。

**仍未闭的首败。** [D-1400-08](KNOWN-DEBT-AND-RISKS.md) 是产品缺陷，ace-abi 454/454 只在临时短盘符根下成立，不关闭。[D-1400-09](KNOWN-DEBT-AND-RISKS.md) 的 `aac1068_t16` 首红单跑通过但原因未定，W4 未找到单跑的回执文件。两项均交 W2。按 §5.3，必验项带已知未闭失败不得改记未来债务后放行。

副本反控 6/6 拒收：重复键、缺键、换键、旧锁 `4e042e32…`、通过无证据、五态之外的状态。

材料在 `D:/autostack/plan-artifacts/plan-1401/auto-lang/r01/delta09/`：`ingest.py` SHA-256 `ad5790bc7051becd28a80554611ca10d9a2687ecd36faefa73e6e223d94576c9`，`ingest.json` `886b24beba31e69042f93e52ca357d642b8f3c17341596c4cdd4fce471ce9524`，`actual.csv` `a15dc8eae6a3dcb271626274e6aa3f9eb15f3ad17d02e620a7e901a1de61fd73`，`actual-w1.csv` `698412a69ed31e71cad2e82137cb7bbb7e660afcf595e1f7ce8d68438146fdd4`，`actual-w2.csv` `7271837ce894874712bd39a2d82c1e42111aa9b52b2bf53bfdf24fbe3b3bd591`。本轮只读核对，无产品构建、无窗口实测、无 Linux/WSL。

**已交办（2026-12-20）。** 三项已写入 [W2 §9](archive/1400-m35-windows-native-abi-acceptance.md)（`1ff2031d30`）。UI-278（`597beb688`）与 OS-102（`bfd7054`）的 §10 前各留一份 W4 待交清单：逐键五态结果与摘要、冻结提交与锁、首败与重放、V-09、H4、回退入口。写入时 1400 专树有未提交的 `source_publication.rs` 改动且 cargo 在运行，W4 未触碰。

**受阻项。** T-05 等 W2 处理 gen1 时限首红（安静机器复测或修正时限的依据）及 D-1400-08、09。T-06 等 UI-278 的 59 键、OS-102 的 120 键、V-09 与现场 H4，以及 auto-ui、auto-os 的冻结输入。T-07、T-08 依次后移。

#### W3a 早验 · 2026-12-20 · 用户授权后由 W4 代跑

用户授权 W4 现在占用桌面跑 UI-278 的 Windows 原生用例，并授权向 1400 会话发催办（已送达）。以下是冻结前早验，不代签 UI-278。

- **UI 锁与语言候选不配。** auto-lang 候选 `17dfb1871f` 经 `6a85db0f` 默认启用 autoparser 前端，新增依赖 `ace-frontend-autoparser`。UI `e5df977921`（锁 `af65e4d8…`）与主线 `597beb688`（锁 `e708e6a6…`）配 auto-down `48cd962f`、auto-web `10db1317` 时，`--locked --offline` 的 tree、test、build 五条命令全部 rc=101、零执行。在一次性探针树对 `e5df977921` 执行 `cargo metadata --offline`，差异仅新增 `ace-frontend-autoparser`、`ace-source-ast` 两包与一条依赖边（补丁 14 行），结果锁 SHA-256 `2a91291a610fe776d1cc606305a0a75d5837a2bc9e7809438dc5ce479acfb67d`。auto-ui 须在采用提交上提交这条锁更新后才有可冻结的 UI 候选，已写入 [UI-278](../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md)（`a1d5f33bf`）。
- **无头用例（探针树：UI `e5df977921` 加上述锁差异、auto-lang `17dfb1871f`、auto-down `48cd962f`、auto-web `10db1317`）。** p022 栈点击 5/5（过滤 1552）；plan275 发现 1、执行 1、通过 1，A 与恢复 A 为 `0→1→2→1→0`，B 为 `0→2→3→2→0`，重开均为 0；auto-ui-tool 构建成功，SHA-256 `744d31d17ddeb4e4f533d28c6c5815dd5b81b47848c6070fbf2b27df9fd63a80`。编译告警沿用原状（runtime 297 条、tools 25 条）。首轮按 UI 原锁执行因上述锁差异零执行，不计。
- **过程失误，如实记录。** 等待脚本把“连续 3 次未见 cargo”当作空闲，实际在第 60 秒已另有 12 个 cargo/rustc 进程，W4 的构建与之重叠约 6 分钟，可能影响 1400 会话当时的计时复测；若其 gen1 安静机器结论取自该时段，须重测。另一次是 W4 的窗口脚本把 `find_hwnd` 的秒级超时误传为 0.15，脚本提前断言，留下 3 个本案启动的 Counter 进程，已按 exe 路径只终止这 3 个并清理。
- **真窗受阻：桌面锁屏。** 试启动 A 时窗口真实出现（PID、HWND 归属核对通过，窗口 DPI 168、系统 168、客户区 840×1190，与 UI-275 一致），但前台窗口是 `LockApp.exe`，后台启动器经输入队列附加也无法取得前台。锁屏下无法观察真实焦点，按键路径也不成立，V-03 不计。T-03 的 8 动作 A/B/A、T-04 双实例与恢复、96 DPI 轮次均**受阻**，等桌面解锁后重跑。
- **T-05 静态核对**（auto-os `5b82222d`）：`apps.manifest` SHA-256 `9c4e0f8eb7805bc6c5863edca6b7ca0c786a873a06db06ef4b1c597ee07b8be8`，`.gitmodules` `5e8e1cb6ee754fb3dd56af07d3d8be5b3167d688dfcef19d85f7f7482e9a9a1a`。29 个入口、无重复 ID、28 个 repo 加 1 个本仓 syslog，全部 active，与 T-01 一致。`verify-app-links.py --metadata-only` 在 `5b82222d` 与主线 `bfd7054` 均以 rc=1 拒绝 auto-get 的 SSH 子模块 URL，OS102-APP-LINKS 仍未闭。

材料在 `r01/delta09/w3a/`，SHA-256：`h2-plan275.log` `02582cd92ae1ff06cecea50337b374b6745690c889677d3993b25813f8ba1813`，`h2-p022.log` `23e8a3b4cf38ac624b7b32e15dac957a4c70ee34f87bbafc61902207b423b444`，`ui-lock.delta.patch` `7a84dab0d16fa6781e8ec37b7dd48cf96ee54231ff04cdd7b71e1fd21ce6514d`，`w3a_window.py` `2a4e70d5a96ff2a0844878ab7aec6a0d8bffe5236d7bb16c2abc2dd4189732be`，另有 `t05-*`。探针组 `D:/autostack/.wt/w4probe/` 经守卫核为 clean 后已删除。`w3a/dev`（约 6.4GB）是本案的构建中间产物，登记为可删除缓存，合入时随材料区删除。`ui-278` 组内的 auto-lang 依赖已切到 `17dfb1871f`，其 UI 锁未动，故该组的 UI 命令在 auto-ui 提交锁更新前仍会以 `--locked` 拒绝。

**UI-278 回交进展 · 2026-12-20 22:03。** auto-ui 主线已提交锁更新 `0662677bd`（仅 `Cargo.lock` 增 10 行，新增 `ace-frontend-autoparser` 包及其依赖边；与 W4 探针在 `e5df977921` 上得到的 14 行补丁相比少 `ace-source-ast` 两处，因主线锁已含该包），随后 `209afb3ae` 记 r02：T-02 的无头 5+1 已重跑、F02 锁修复，原生工具构建与变异反控未做，T-05 已复核。W4 核对：auto-ui `6120d9167` 的锁 SHA-256 `99394a0abf368f35e743269ea7380f73455662b97499cb963c5b6ce484eeb1de`，配 auto-lang 主线 `ca8ff447ca`（非文档与 `17dfb1871f` 零差异）时 `cargo tree --locked --offline -p auto-ui-runtime --features ace-bridge -e features` rc=0，5439 行。W3a 由 UI-278 主验，W4 此前用 `e5df977921` 加探针锁差异做的无头结果只作对照，不计入 UI-278 的正式证据。桌面仍为锁屏，真窗 T-03、T-04 两侧都未执行。

**UI-278 关闭 T-02 · 2026-12-20 22:10（auto-ui `36219d8ee`）。** 在 UI `05bfe449c`、Lang `17dfb1871f` 上 `--locked` 重跑无头 5+1 通过，auto-ui-tool 构建成功（SHA-256 `5d5fdced929b39eb6a249eaea3673a43156fb25c20d200d4916382f928de2ceb`，与 W4 早验的 `744d31d1…` 基面不同，不混用）。两项变异被拒：改错内联路径时用例报 `B accepted the stale A expectation`（rc 101），同一动作分发两次时 A 得 2 期望 1（rc 101）；还原后对照 1 通过。UI-278 报 UI 候选 `0662677bd`，并申请原生 168 与 96 DPI 两个独占且解锁的桌面时段执行 T-03、04、06。W3a 的真窗与 T-06 现同时卡在桌面锁屏。

#### W3a 真窗对照 · 2026-12-21 · 用户授权“可以真窗”后由 W4 代跑

桌面已解锁（前台 `Antigravity.exe`），会话 DPI 216（225%）、客户区 1080×1530，不是 UI-278 申请的 168 与 96 两档。**本节只作对照，不代签 UI-278，也不改 W3a 台账**：所用 `auto-ui-tool.exe` 仍是上面探针树的 `744d31d1…`，与 UI-278 正式构建 `5d5fdced…` 基面不同；T-06 的 OS-100 Windows 项与版本回退不在本节范围。

- **输入方式（实测结论）。** 按键用投递到该 HWND 的 `WM_KEYDOWN/UP`，全程有效。鼠标方面：投递的 `WM_MOUSEMOVE/WM_LBUTTON*` 未被接收（`seq-A`，分发仅 `Inc`、`Dec`）；`SetCursorPos` 加 `mouse_event` 的真实指针注入也未被接收（`seq-A2`、`seq-A3`，光标落在窗口内、窗口为前台，6 次点击分发为 0）；同步 `SendMessageTimeout` 到该 HWND 有效，最终采用。关闭用投递 `WM_CLOSE`，后续各轮 0.2～0.5 秒内退出、rc 0；首轮 `probe-A` 的 `WM_CLOSE` 未生效、窗口存活至 120 秒持有期以 rc 1 结束（`verification deadline reached`），原因未查明，保留。
- **T-03 八动作序列。** 动作 `+、↑、Solarized、切换明暗、↓、Reset、Auto、切换明暗`。A（`seq-A4`、`seq-A5`）、B（`seq-B`）、恢复 A（`seq-R3`）分发均为 8 条、顺序一致：`+、Inc、UseSolarized、ToggleMode、Dec、Reset、UseAuto、ToggleMode`；状态 A 与恢复 A 为 `0,1,2,2,2,1,0,0,0`，B 为 `0,2,3,3,3,2,0,0,0`；九帧左上角色 A、B、恢复 A 均为 `ffffff ×3、fdf6e3、002b36 ×3、09090b、ffffff`。与 UI-275 原生 168 DPI 的 A 序列逐帧一致。各轮重开（`reop-A`、`reop-B`、`reop-R`）分发为空、计数 0、rc 0。全部帧取自前台窗口（`focus: true`）。
- **首次红，如实保留。** 恢复 A 的前两轮（`seq-R`、`seq-R2`）6 次点击全未被接收，分发仅 `Inc`、`Dec`，九帧全 `ffffff`，失败帧上无悬停态；输入与 `seq-R3` 相同、驱动相同。同一驱动下 A 5 轮中 3 轮点击为 0，B 1 轮通过，恢复 A 3 轮中 2 轮为 0。失败是整轮全无、不是个别动作丢失，且无悬停态，倾向于同步鼠标消息未被取作光标移动；未定位到接收端，**不判环境归因**，交 UI-278 在正式工具与 168、96 DPI 时段判定。
- **T-04 双实例。** `dual-A2`：甲 `↑` 得 1，乙 `↓` 得 −1，甲点 Reset 得 0（甲、乙分别为 0、−1）；关甲 rc 0，分发 `Inc、Reset`；乙继续 `↑` 得 0，关乙 rc 0，分发 `Dec、Inc`；重开甲为 0，`↑`、`↓` 后关闭 rc 0，分发 `Inc、Dec`、终态 0。两实例各自前台切换均成立。首跑 `dual-A` 到关乙为止结果相同，重开甲一步因驱动脚本缺陷未执行，不计。
三轮的九帧 PNG 全部留存，可供 UI-278 逐帧比对。

材料 `r01/delta09/w3a/`：`w3a_window.py` `badefeb696126e867132be68047274564e40d8e620c92bc2bc3e729237360df0`（`seq-A` 为投递版、`seq-A2/A3` 为真实指针版，早于该版），`w3a_dual.py` `06bec49f5f8ccf7cf9ddab90262bd9433f66d246c7bb88d02bf575a6ee62cc8f`，`layout.json` `6ef7f7034cc780333cf14f56ebdd3cb58a8e781bfe103034a9729412b419782c`。`watch.jsonl`：`seq-A4` `83fa0a9d…1337cf`、`seq-A5` `032e4cb9…9346ad`、`seq-B` `25f15ca3…6dc305`、`seq-R` `9e252e8a…93223`、`seq-R2` `c6dfe97a…23855`、`seq-R3` `f5e80121…89f9d8`、`reop-A` `5b4a40e7…9373b4`、`reop-B` `47363802…28983`、`reop-R` `527a2f5e…23bb8e`、`dual-A2` `8f8ca5e7…ce89d`。遗留进程已按 exe 路径核查为 0。

#### T-03 · 消费仓锁与语言候选的配对核查（2026-12-20 22:15）

UI-278 的 F03 提示 auto-man 锁也未跟随语言默认前端。W4 据此对各消费仓主检出做一次只读配对检查：`cargo tree --locked --offline`（仅解析元数据，不编译，不改锁），语言侧为 auto-lang 主线 `ca8ff447ca`（非文档与候选 `17dfb1871f` 零差异）。原件在 `r01/delta09/lockpairs/`。

| 仓 | 主线提交 | 锁 SHA-256 前 12 位 | `--locked` 结果 | 锁内是否有 `ace-frontend-autoparser` / `ace-source-ast` |
|---|---|---|---|---|
| auto-ui | `6120d9167` | `e708e6a6…` 已由 `0662677bd` 更新 | rc 0 | 有 / 有 |
| auto-man | `90e75da943` | `4bc373caa1cb` | rc 101，拒绝更新锁 | 无 / 无 |
| auto-os（`host/desktop`） | `bfd7054` | `ddd550a63681` | rc 101，拒绝更新锁 | 无 / 无 |
| auto-web | `10db13179a` | `3d7dcd882a74` | rc 101，拒绝更新锁 | 无 / 无 |

auto-down、auto-musk 根目录无 `Cargo.toml`，不在本检查内。三个失败仓的锁都没有语言 `6a85db0f00`（新增 ace-source-ast、ace-frontend-autoparser 并默认启用 autoparser 前端）带入的包，与 auto-ui 修复前的症状相同。W4 未让 cargo 改写这三份锁，故“仅差这两个包”尚未逐仓证实，只知 auto-man 的差异 UI-278 已探得为 16 行。

**对冻结的影响。** 这三仓在各自提交锁更新之前，都没有能与语言候选 `17dfb1871f` 配对的版本：凡以 `--locked` 运行的构建与用例都会零执行。auto-web `10db13179a` 同时是 auto-ui 与 auto-os 的依赖 pin，auto-os 的 25 个挂载里也有它；更新 auto-web 锁会牵动这些 pin，须由各责任仓按自己的流程提交并回交新的采用提交。auto-man 影响 W3a 的 install 三键与 T-06 的安装回退演练；auto-os 影响 OS-102 的 x64 CLI 与 Wayland 键，以及 W3a 的桌面宿主键。T-03 在这三仓回交前不能冻结。

#### T-05 · W2 回交汇入（增量 10）· 2026-12-20 22:40

W2 在 [1400 §9 “W2 回交”](archive/1400-m35-windows-native-abi-acceptance.md)（`7845629566`）处置了交办三项，并撤回自己两条零执行记录（r07 的 gen1“隔离重放通过”、D-1400-08 首版登记里的错误梯子）。W4 在专树运行 `python -I -B "$P/delta10/ingest10.py"`，exit 0，0.077611s。

**回执核对。** `r07/sweep/s1`～`s5.log` 每份均为 `running 1 test`、`1 passed`，用时 8.96、7.94、9.23、8.99、8.11s（门 10s）。`fx3-abi-long/results.json` 为 ace-abi 458/458、子校验有效、gate 为真；`fx2-abi-short` 457/458，唯一红项是 D-1400-10；`fix-run` 中 ace-native 545、ace-av 2624、ace-aac-syntax 56 全过，ace-abi 7 红作废。`t16.txt`、`t16-stage.txt` 摘要相符。**一处登记笔误**：1400 §9 把 `sweep/s4.log` 记为 `…6bfee6d3a827d64806`，文件实为 `1f77cf542ea61912580104a1a6a63eb83a4888fa672f29b6fee8d3a827d64806`（差第 51 位；文件修改时间 22:08 即运行时刻）。W4 以文件为准，已请 W2 更正。

**候选变更。** D-1400-08 的修复 `4ff17c14c0` 已在 master，只改 `crates/abi/src/source_publication.rs`，锁与组表未变。auto-lang 候选由 `17dfb1871f` 推进到 **`4ff17c14c0`**。按 §5.3 先作废受影响记录：`cargo tree -e normal,dev` 显示 ace-abi、ace-av（测试的 dev 依赖）、ace-aac-host-conformance 链接该 crate，ace-a2x、auto-generation-core、ace-native 和三个 case-parity 目标不链接。ace-abi 已在修复版重验 458/458；**ace-av 与 ace-aac-host 的证据取自修复前**（W2 的 `fix-run` 跑在首版修复 `5d4d42b5a5` 上，与最终版只差该文件的后一步解析），须在 `4ff17c14c0` 重跑后回填。证据引用这两组的 18 键（W1 10、W2 8）在总账中降为待验。

**状态变化。** gen1 两键由失败改通过（环境归因，首红保留，不改时限）。1407 V4 的 B10 由待验改已批准不适用（W2 正式请示，依据 1407 §9 V4：B10 仅扩 Spark 树，Windows 入口拒绝、产出 0）。新增三键：D-1400-08 通过；D-1400-09、D-1400-10 失败，均未闭。

| 分线 | 通过 | 已批准不适用 | 失败 | 待验 |
|---|---:|---:|---:|---:|
| W1 | 31 | 0 | 0 | 16 |
| W2 | 37 | 1 | 2 | 8 |
| W3a | 0 | 0 | 0 | 59 |
| W3b | 0 | 0 | 0 | 120 |

合计 **274 键**：68 通过、1 已批准不适用、2 失败、203 待验。未闭：D-1400-09（descriptor 阶段预算余量 1.8 倍，交 AAC 语义负责人）、D-1400-10（根因未定）。按 §5.3 这两项关闭前 W2 不能签。材料 `r01/delta10/`：`ingest10.py` SHA-256 `07cf205c9ceda4a0d6564ce60de073a662b7a0b3a2912d69a7930bd7af7d5be3`，`ingest.json` `2dde8bc3356ec31989c19cf55c8496742ec660dfe90840d3b33ee2ca3e0ba04f`，`actual.csv` `07f70cddfcbfd594d55c2bfecfb6a887da759a5d6febd04a1ae68af5a9d668d8`。

#### T-05 · 修复版重跑回填（增量 11）· 2026-12-20 22:50

W2 在 `4ff17c14c0` 的产品内容上重跑并更正了 s4 摘要的笔误（1400 `86b4739cb0`）。W4 在专树运行 `python -I -B "$P/delta11/ingest11.py"`，exit 0，0.020086s。`r07/av2-run/results.json` SHA-256 `4c456faa37783cb3d5a9fd2b777af5db1a783069557ad5103d866e11d6e7d821`，gate 为真，source_state 与 prepared_source_state 相同：ace-av 2624/2624（原忽略 1）、ace-aac-host 22/22，两组子校验有效、未执行表与错误表为空。W2 运行树 `fd257cd449` 与候选 `4ff17c14c0` 的非文档差异为 0。增量 10 暂挂的 18 键（W1 10、W2 8）据此回填为通过，证据前缀注明重跑来源。

| 分线 | 通过 | 已批准不适用 | 失败 | 待验 |
|---|---:|---:|---:|---:|
| W1 | 41 | 0 | 0 | 6 |
| W2 | 45 | 1 | 2 | 0 |
| W3a | 0 | 0 | 0 | 59 |
| W3b | 0 | 0 | 0 | 120 |

合计 **274 键：86 通过、1 已批准不适用、2 失败、185 待验**。W2 仅剩 D-1400-09、D-1400-10 两项失败未闭；W1 的 6 项待验与增量 09 相同。材料 `r01/delta11/`：`ingest11.py` `52f7246e97a5391018dce19899537ff2d43bbf6558389c12ea09de2a84319f8c`，`ingest.json` `162d2df533e078f183ba3eb5b9717a1429bda82652523cfb3920e7e4af83d54d`，`actual.csv` `bf3c7a9b570aba27a435155c4189def9f14bb24edbd81de1afce1810eab73043`。

### 2026-12-21 · stage: new · PLAN-1401 · revision: 4 · outcome: pass（仅分工修订） · next: work（T-03）

用户确认两台主机、四种系统与架构组合。原计划 r3 文本 SHA-256 为 `18310264fbc1e09377a676659db565934dfd6db570df6f4ae295a4f8a32b5860`。本次仅修订计划，未新增验证通过项。此前排期和等待条件保留作历史，当前按 §§4、6～8 及 [分平台交接表](../design/strategy/v06-m3-m35-execution.md#handoff) 执行。

接收 1413-W、B07-W、B07-A、B08-W、B08-A、B09-W、B09-A、S5b-W、S5b-A。保留原有验证和未决项，按本版分工完成目标环境的实测或签收核对。

采用版本、工具或场景变化时，原证据仅供对照，补验受影响项。本次修订不扩大执行、发布或环境操作授权。

#### T-03 增量 12 · 2026-12-21 九仓同步、274+17 键对账、实际验收顺序与首批复核

- **九仓同步与配对检查（`D:/autostack/plan-artifacts/plan-1401/auto-lang/r01/delta12/repos-snapshot.json` SHA-256 `c68ddcf43c6c448e03bf8959e9ed487113abf2c059458a613f0186949237625c`）**：全部 9 仓已完成 `git pull --rebase`（保留工作树与未提交修改）；3 处纯文档变基冲突已无损合并（`auto-ui` 原 `0662677bd` 锁补丁因上游已含被自动跳过）：`auto-lang@8132195d86`（其后仅增 `adaf1ea732` 文档记录）、`auto-ui@9bf62b0525`（其后仅增 `f09377c24` 文档链接）、`auto-os@5b323af79b`、`auto-man@e70dca7f64`、`auto-term@893c1064db`、`auto-notes@56d8e67df2`、`auto-explorer@dd6b5d7789`、`auto-launcher@644a21f4d9`、`auto-os-config@721e3f41dd`。25 个 `auto-os` gitlink 全部入表。`--locked --offline`：`auto-lang`/`auto-ui`/`auto-man`（`F03` 已闭）/`auto-term` 为 rc 0；**`auto-os`（`F04`）与 `auto-web` 仍为 rc 101，T-03 仍未冻结。**
- **271 → 274 键与新增 17 个移交键对账**：`delta08` 271 唯一键 ⊆ `delta11` 274 唯一键（仅增 `D-1400-08/09/10`：W1 41P/6Pending、W2 45P/1NA/2Fail、W3a 59Pending、W3b 120Pending；合计 86 通过 / 1 已批准不适用 / 2 失败 / 185 待验）。`v06-m3-m35-execution.md` 第 3 版 §5 新增 17 个移交键登记于 `delta12/handoff-scope.csv`（SHA-256 `c941843286ee83a9d67911c82dea4757b1b6c8c5c237d0539a0bfc727e660f8c`）：1 个留 Spark（`S5b-K`），10 个归 Win 第一批 M3.5/UI-261（`1413-W`、`B07-W`、`D05-W`、`B08-W`、`B09-W`、`S5b-W`、`B07-A`、`B08-A`、`B09-A`、`S5b-A`），6 个归 Win 第二批 M3 安装态（`D05-A`、`C03-A`、`C04-A`、`C05-A`、`C06-A`、`C07-A`）。`dep-impact.log`（SHA-256 `5f4e65508ae12cf268bdc3678d97877f24881d7d05b340c60e6e2ddbc5ed5232`）证明 `4ff17c14c0..8132195d86` 非文档改动仅 `auto-terminal-core/src/engine.rs`（`0d6835774a`）。
- **实际验收顺序与首批结果**：
  1. `1399`（W1）/`1400`（W2）@ `8132195d86`：`auto-terminal-core` 7/7、`auto-host-runtime` 143/143 + 5/5 doc、`1413-W` 定向（`plan1413_app_backend` 5/5、`web_lib::tests` 11/11、`a2r-std plan1413` 3/3、`plan910_tests` 12/12、`plan727` 1/1、`ace-a2x-ts` 82/82）全部 exit 0；`m35_group_audit.py` exit 0；W2 责任组非文档零差异。`D-1400-09`、`D-1400-10` 仍 **OPEN FAIL**。
  2. `UI-278`（W3a）@ `9bf62b0525`/`e70dca7f64`/`893c1064db`：`D05-W` **`19/19 + 8/8` PASS**（关闭 `F03`）；`B07-W` 无头 CLI **`8/8` PASS**（8 窗口用例待 `Man-009` 与桌面）；`plan286` **`4/4` PASS**、`plan275` **`1/1` PASS**；**新增两项失败**：`B08-W` `autoterm_core.dll` `engine_ffi_integration` 3/7 报 **`0xC0000005` 崩溃**（交 `auto-term`）；`B09-W` `plan116_av_package_media` 整组 **3/6 FAIL**（单跑 3/3 PASS，属共享状态隔离缺陷，交 `auto-ui`）。
  3. `UI-261`（B06）@ Aunix live Wayland：`plan261_desktop_input_and_file_services` **`4/4` PASS**、`linux_rq_clients` **`4/4` PASS**；物理交互检查待解锁 COSMIC 控制台。
  4. `OS-102`（W3b）@ Aunix H3：`A.out`/`B.out` 30 路径闭包、`ELF64 x86_64` 与 SHA-256 逐字节吻合，4 项 `ui-desktop` 负控均 `rc=1` 拒绝。
- **缺件台账（`delta12/missing-deliverables.json` SHA-256 `3a13c4ee28560a448adfbf4c619e15b513b602589467100a82dd1dd8609b7395`，14 项）**：`auto-os` F04 锁、`auto-web` 锁、`auto-os-distro` 本机检出、`origin/codex/os-105` 未合入、`Explorer-009` 未合入、`Launcher-005`（`auto-ui@a66a245c` 未落主）、`Term-031`/`Config-018` 草案 0/6、`Man-007` 0/9、`Man-009` 3/6、Aunix VM 缺 `libmpv`/`mpv` 与 `libautoterm_core.so` 与 V-09 x86-64 产物、`D-1400-09/10`、`OS102-APP-LINKS`（另增本轮 `B08-W`/`B09-W` 两项失败）。**T-03 仍未冻结，不签收 W4。**

#### 增量 12 终态 · W1（1399）与 W2（1400）@ `3d0aafb620` 全部闭环并归档（2026-12-21）

- **候选推进**：`auto-lang` 从 `8132195d86` 推进至 **`3d0aafb620586d2f24c4eb7a63eec7548a0ddb4c`**（含 `D-1400-08` `4ff17c14c0`、`D-1400-10` `17e965dd5c`、`D-1400-09` `3d0aafb620`；`Cargo.lock` `5808a67e…`、组表 `2f9da792…` 未变）。[1399](archive/1399-m35-windows-language-aac-acceptance.md) 与 [1400](archive/1400-m35-windows-native-abi-acceptance.md) 已完成独立复审、归档及守卫清理（双组工作树均 `wt-guard: clean`，D 盘可用恢复至 **107.25 GB**）。
- **独立核验入账（`delta12/ingest12.py --controls`，exit 0）**：逐一重算 `r06/{w1-run,case-av-run,case-a2r-run}` 与 `r09/{gen1-only-run,case-ac-run,case-gen1-run,batch-all/run}` 全部 `results.json` SHA-256 及 `gate_passed: true` / `child_validation.valid: true` / `errors: []` / `not_run: []`；**7/7** 副本反控拒绝（重复键、缺键、换键、旧锁、空证据、非法状态、未闭首败标通过）。`delta12/actual.csv` SHA-256 `c18b3e547f2fabdfa3e518becae0f93c11569c19f238ed2cf0d90a5b8731a85e`，`delta12/ingest.json` `0ad5b137ea8137b1cf9fc6dbf8cc8a15d46687977fdaaf8d9ddfa4eb34b1fd8a`。

| 分线 | 通过 | 已批准不适用 | 失败 | 待验 | 说明 |
|---|---:|---:|---:|---:|---|
| W1（[1399](archive/1399-m35-windows-language-aac-acceptance.md)） | **47** | 0 | 0 | 0 | `@3d0aafb620` 全部闭合；`1413-W` **通过** |
| W2（[1400](archive/1400-m35-windows-native-abi-acceptance.md)） | **47** | **1** | 0 | 0 | `@3d0aafb620` 全部闭合；`D-1400-08/09/10` 均 CLOSED；B10 已批准不适用 |
| W3a（`UI-278`） | 0 | 0 | 0 | **59** | 外仓未交（另见上段 `B08-W`/`B09-W` 失败） |
| W3b（`OS-102`） | 0 | 0 | 0 | **120** | 外仓/Aunix VMware 来宾/H4 未交 |

- **合计 274 键：94 通过、1 已批准不适用、0 失败、179 待验**（`1413-W` **通过**；批量回归 [`.last-batch-regression.json`](.last-batch-regression.json) **35/35 调用、1,674/1,674 PASS @ `3d0aafb620`**）。
- **本案诚实保持 `executing`**：`delta12/missing-deliverables.json` 已移除已闭的 `FAIL-D-1400-09/10`，**仍剩 12 项外部阻断**：`LOCK-AUTO-OS`（F04）、`LOCK-AUTO-WEB`、`REPO-DISTRO`、`BRANCH-OS-105`、`UNMERGED-EXPLORER-009`、`UNLANDED-LAUNCHER-005-UI`、`DRAFT-TERM-031`、`DRAFT-CONFIG-018`、`WIP-MAN-007`、`WIP-MAN-009`、`VM-LIBMPV`、`OPEN-OS102-APP-LINKS`（另有上段 `UI-278` 报的 `B08-W` 崩溃与 `B09-W` 隔离失败）。按 §5.3/§5.4 未闭项不得冒签，待外仓与 Aunix 现场交齐后推进 T-04～T-08。

#### T-03 增量 12 补记 · 2026-12-21 B08-W / B09-W 修复与 auto-os / auto-web 锁验证闭环

- **`B08-W` · 通过（`auto-term@053feba14dd2f04425b32aaeb61ee0ceafacad10`）**：`crates/autoterm-core/src/pty.rs` 在 Windows 下于 `writer`/`master` 释放后执行 `reader.join()`（并在 `stopping` 期间退出背压等待、丢弃尾字节），消除 `FreeLibrary` 卸载竞态 `0xC0000005`；Linux 顺序不变。新构建 `target/debug/autoterm_core.dll` `1455104` 字节、SHA-256 `62d5061257ccbfd424c310f82dbe0f4874f3361ea95b03c63db364636eed8580`；`main` 主检出 `engine_ffi_integration` 连续 2 轮 **`7/7 PASS`（`6.71s` / `7.31s`，exit 0，零 `0xC0000005`）**（另修复专树 3 轮均 `7/7`），`autoterm-core --lib` **`6/6 PASS`**、`--test ash_integration` **`8/8 PASS`**、`--test pty_lifecycle` **`1/1 PASS`**。如实保留无关既有失败项：`ctrl_event::interrupt_falls_back_on_helper_failure`（专树 `2/3`、`1` 忽略；与 `pty.rs` 无关，未改预期）。
- **`B09-W` · 通过（`auto-ui@46ff3192e2421b25250e6602a53aee9ca64f2122`，关闭 `DEBT-022`）**：`crates/auto-ui-runtime/src/ui/{ace_node_desktop.rs, ace_route_desktop.rs}` 新增 `owned_sessions` 会话归属追踪，限定 `script_settled()` / `evidence()` 仅统计 `self.owns_session(s.id)` 拥有的会话，并在 `install_bridge()` 清除 `RwLock` poison。`master` 主检出 `ace_node_desktop_window --prep-only` rc 0、`plan116_av_package_media` 连续 2 轮 **`6/6 PASS`（`3.44s` / `2.54s`，每例 < 10s，exit 0）**、`plan286_scale_media_lifecycle` **`4/4 PASS`（`0.58s`，exit 0）**。
- **`auto-os@2fc0c89`（`F04`）与 `auto-web@41f490c`（`F05`）锁闭环**：`auto-os` 主检出 `cargo tree --locked --offline --depth 0` rc 0（锁 SHA-256 `e2d0d8979d85d99002f5579f2d4ed2ddc0b80c0583298ca1a0313e9e1297c64c`）；`auto-web` 主检出 `cargo tree --locked --offline --depth 0` 与 `cargo check --locked --offline --workspace`（`46.84s`）均 rc 0（锁 SHA-256 `60ecc7e0852c1e8f0fd8ae4c85bee73bca800a6b72d52c441a53e968cd55bd75`）。
- **台账与清理**：`delta12/missing-deliverables.json` 已移除 `LOCK-AUTO-OS`、`LOCK-AUTO-WEB`（新 SHA-256 `c790e9c8fe9702d0d30bbbf087ab7c715d0f4e4525767230dfcda5e4c3fd0032`），**仍剩 10 项外部阻断**：`REPO-DISTRO`、`BRANCH-OS-105`、`UNMERGED-EXPLORER-009`、`UNLANDED-LAUNCHER-005-UI`、`DRAFT-TERM-031`、`DRAFT-CONFIG-018`、`WIP-MAN-007`、`WIP-MAN-009`、`VM-LIBMPV`、`OPEN-OS102-APP-LINKS`。临时工作树组 `D:/autostack/.wt/fix-m35-blockers` 经 `wt-guard.ps1` 6/6 `clean` 后完整移除（4 条临时分支删除），`D:/autostack/plan-artifacts/fix-m35-blockers` 已按 2026-10-31 规则删除（日志摘要留存：`auto-term-verify.log` `c440499c…`、`auto-ui-verify.log` `c7f70b55…`、`auto-web-verify.log` `05cc9445…`、`auto-os-verify.log` `44451359…`）。本案仍诚实保持 `executing`，待外仓与独占桌面 / Aunix 现场交齐后推进 T-04～T-08。

#### T-03 增量 13 · 2026-12-21 12 项外部阻断集中交付（11 项闭环、1 项推进至 3/6 并精确定位）

按用户指示在本会话集中交付原 `delta12/missing-deliverables.json` 的 12 项外部阻断。**11/12 已全部闭环并合入/同步至 Windows 各仓主分支**，剩余 1 项（`DRAFT-CONFIG-018`）推进至 `3/6` 并定位到 `auto-ui` `rust-ui` 代码生成的真实阻断。收据位于 `D:/autostack/plan-artifacts/plan-1401/auto-lang/r01/delta13/`（`repos-snapshot.json` `02571738b19adfb6ab8c742d848f43359a6de1deb518fc4b025d6ed8483ac9f`、`closed-blockers.json` `c8803c0818cd7ce612e9e3c52a48510cd6f78fdaec5531f04549c76885034e0f`、`missing-deliverables.json` `91f5e8924ee84cdc9201a8ce650a530a2065009903716ef93b8ffa21d4f49d37`）。

| # | 阻断项 | 状态 | 仓 / 目标与提交 | 核心验证摘要 |
|---:|---|---|---|---|
| 1 | `UNMERGED-EXPLORER-009` | **CLOSED** | `auto-explorer@b88dcdd1e4` | 自 Spark 快进同步归档 `PLAN-009`、`docs/reports/plan-009.md`、`docs/reviews/plan-009.md` |
| 2 | `REPO-DISTRO` | **CLOSED** | `D:/autostack/auto-os-distro@1097f41c9e` | 自 `E:/AutoOS/src/auto-os-distro` 干净克隆，`flake.lock` `aef717f9cd42bf03…`，`origin` 指向官方仓库 |
| 3 | `LOCK-AUTO-WEB` | **CLOSED** | `auto-web@41f490cdd0` | `Cargo.lock` `60ecc7e0…`（与我方验证 `78a6ef6` 逐字节一致）；`--locked --offline` lib 单测 **170/170 PASS**（1 忽略，0 失败） |
| 4 | `UNLANDED-LAUNCHER-005-UI` | **CLOSED** | `auto-ui@3d8df5e4eb` | 将 Spark `a66a245c` 干净变基至含 `B09-W`（`46ff3192e`）的 `master` 并合入；锁 `99394a0a…`；`ace_app_storage` 2/2、`surface_io` 1/1、`widget_host` 5/5 PASS |
| 5 | `LOCK-AUTO-OS` | **CLOSED** | `auto-os@2fc0c89`（现 `41d04da`） | 配 `auto-ui@3d8df5e4eb`、`auto-lang@3d0aafb620`、`auto-web@41f490cdd0`：`cargo tree --locked --offline` exit 0；`os-desktop` 41/42（唯一红项为裸工作树缺 `apps/auto-todo/pac.at`） |
| 6 | `BRANCH-OS-105` | **CLOSED** | `auto-os@03818e3` | 合并 `origin/codex/os-105` 进 `main`；`test_m35_spark_ledger.py` **7/7 OK** |
| 7 | `OPEN-OS102-APP-LINKS` | **CLOSED** | `auto-os@256884da81` | `apps/auto-get` 改 HTTPS；新增 `apps.pins.json`（25 现役 + 退役 `auto-kanban`），保留历史 `v0.6-app-import.json`；`verify-app-links.py --metadata-only` exit 0（`result: pass`），`test_app_links.py` **12/12 OK**，`DEBTS.md` 已闭 |
| 8 | `VM-LIBMPV` | **CLOSED** | Aunix VM `visus@192.168.29.131` | 安装 `nixpkgs#mpv-unwrapped`（`mpv v0.41.0`、`libmpv.so.2.5.0` SHA-256 `6566e17e…`）；`ctypes` `mpv_client_api_version: 0x20005`（`delta13/vm-libmpv.log`） |
| 9 | `WIP-MAN-009` | **CLOSED** | `auto-man@cfacb38d10` | Spark 归档 `6/6` 并同步 Windows；`p009` **4/4（9.63s）**、`Xvfb :19` 双实例 `av-rq`（A `0→1→2`、B `0→1`、`HostLost rc=0`、零 socket 残留）、R-06（`a222328`）复核通过，F-04（20.039s）定性既有基线 |
| 10 | `DRAFT-TERM-031` | **CLOSED** | `auto-term@f35d43b108` | 合并 Spark 归档 `6d964c2` 与 Windows `B08-W` 修复 `053feba`；`--cwd > AUTOTERM_CWD > profile`（`cwd_precedence` 1/1）、`linux_pty` 7/7、`pty_lifecycle` 1/1、`linux_engine.py` 6/6、`verify_term_031.py` V-01～04 全过（中文空格目录、`stty 35 120`、`proof.txt` `2689367b…`、`INT_RC=130`、`exit 37`、零孤儿、`av-rq` 重开 2/2） |
| 11 | `WIP-MAN-007` | **CLOSED** | `auto-man@b55f782d8e` | Spark 归档 `9/9` 并同步 Windows；新增可选 `crates/auto-man-install-ui`（含 `auto-install-ui-host`）、`apps/install-ui/`、`installfp` 0.1.0、Nix/`.desktop`、`SD-01`（`SD-02` 无需变更）；`Cargo.lock` 仅增本地包、`auto-man-install` 零 UI 依赖；**42/42 PASS**（`V-01..08` 8/8 在 0.34s 内完成）；`Xvfb :22` AV 冒烟 **`frames_rendered: 19, errors: []`** |
| 12 | `DRAFT-CONFIG-018` | **OPEN（3/6）** | `auto-os-config@58340ce59d` | `backend-only`（9 模块/HTTP 400×4/只读拒绝/并发合并/损坏恢复/备份失败分离）、`av-independent`（`frames: 22, errors: []`）、`av-rq`（`adopted: true, rev 694`）、`V-04` PTY/缺库/断服均通过；原始 `collection_browser.at` 现已可发射 A2R（`source_sha256 0e820ec4…`，14 端点），**真实阻断转为生成的 `autonix-os-config/src/main.rs` 含 333 项 `rustc` 错误**（`PLAN-027` 拒收 `disabled`/`text`/`value`/`checked`、`E0425 List`、`E0061` 参数数量不匹配），交 `auto-ui` `rust-ui` 发射器线处理 |

- **守卫与清理**：所有本轮临时工作树（Windows `fix-web-lock`、`land-launcher-005-ui`、`os-w4-blockers`；Spark `man-009-close`、`term-031`、`config-018`、`man-007`）均经 `wt-guard.ps1` 或 `find -type l` 核验零链接后完整移除，对应临时分支与 Spark 计划材料目录已清理。
- **诚实保留 `status: executing`**：`delta13/missing-deliverables.json` 仅余 1 项 **`CONFIG-018-A2R-CODEGEN`**；同时 W3a（`UI-278` 59 键）与 W3b（`OS-102` 120 键 + Aunix H4）终态回执尚未收齐，按 §5.3/§5.4 未闭项不得冒签。

#### T-03 增量 14 · 2026-12-21 第 12/12 项外部阻断 `DRAFT-CONFIG-018` 闭环归档（外部阻断清零）

- **阻断清零（`12/12 CLOSED`，剩余 `0`）**：收据位于 `D:/autostack/plan-artifacts/plan-1401/auto-lang/r01/delta14/`（`missing-deliverables.json` `[]` SHA-256 `37517e5f3dc66819f61f5a7bb8ace1921282415f10551d2defa5c3eb0985b570`、`closed-blockers.json` `6746f147a0e122cfc293d3da897167782e33f21ccdabf33d74ae133518cae732`、`repos-snapshot.json` `6bbd1b2e73a8fcb20c098df70fffd86a2078706dd0d4fc3c8ef462aead73f548`）。
- **`DRAFT-CONFIG-018` / `CONFIG-018-A2R-CODEGEN` · CLOSED（`auto-os-config@d5523a69ab926f423733a52006ffb1c83f14af68`，6/6 已归档并同步双端）**：
  - **根因 1（333 项 `rustc` 编译错）**：Spark 本地 `auto-ui/target/debug/emit-aunix-a2r-app` 陈旧（构建于 `2026-12-20 09:14`，早于 `PLAN-283/284/285` 合入）；从 `auto-ui@b77bc55c` 重建后发射产物 `cargo check --offline` 立即 0 错误（`source_sha256: c1f39e59…`、`a2r_lib_rs_sha256: 47fe3c6b…`，与 `PLAN-285` 报告逐字节一致），**无需修改 `auto-ui`**。
  - **根因 2（A2R 启动期 panic）**：实跑 `a2r-independent`/`a2r-rq` 捕获 `view.rs:2121:44: button requires onclick`（`client_rc=101`）；定位发射产物 22 处 `View::button(...)` 缺 `.on_click(...)`（`desktop_page.at` 21 个激活态按钮 + `theme_picker.at:30` `settings-trigger`），于 `2761e2c536` 显式补齐 `onclick: .Noop` / `onclick: .Toggle`（`MISSING_ON_CLICK_COUNT=0`），并加固 `tests/verify_spark_settings.py`（裸 `Xvfb` `xwininfo -root -tree` 回退 + `client_healthy` 反 panic 门禁 + `cargo check --offline` 先行解析锁）。
  - **五模式全过（私有 `Xvfb :23`，`client_healthy: true`，0 panic）**：`backend-only` **PASS**（9 模块、4×HTTP 400、只读/并发/损坏/备份失败分离、`port_released: true`）；`av-independent` **PASS**（`0x200002`、`port_released: true`）；`av-rq` **PASS**（`rq17`、`adopted: true`、`0x200002`、`listener_gone: true`）；`a2r-independent` **PASS**（`0x200002`、`port_released: true`）；`a2r-rq` **PASS**（`rq18`、`adopted: true`、`0x200002`、`listener_gone: true`）；`V-04` 核 `libautoterm_core.so`（`de5be768…`，22 项 `autoterm_engine_*` 导出、缺库 `OSError`、断服 `URLError`）。
  - **A2R `spark-arm64-dev` 产物摘要（`ELF64 DYN AArch64 PIE`）**：`source_sha256: b96e290165a1ef65da35563ad61e1f7d86fb92f0f4f34f43ae6e51f729544469`、`a2r_lib_rs_sha256: b831a25655c4986a0831636208b1addb088c548a22b4b8315bd1dcc414f5af50`、`Cargo.lock: 6b69a88b5822b9a292441fc0a81d648825d96143cda243626b1a22597cbedd67`、`elf_sha256: 9ce3b1a03350c7b88a8457c328b63160b1a1dbfcfd24781b5e498f8515b50654`、`manifest_sha256: 3ba1c08cf40bc005e6ab87ffe12efb117f07d8a10daff33545d5d7fedd2c6c41`、`release_sha256: 82dc70e0dea3490a68767a36995496ca4b87c55df3c7edb1d4138fb16613b649`。
  - **归档文档**：[PLAN-018](../../../auto-os-config/docs/plans/archive/018-m3-settings-persistence-and-pty.md) · [review](../../../auto-os-config/docs/reviews/plan-018.md) · [report](../../../auto-os-config/docs/reports/plan-018.md) · [spec](../../../auto-os-config/docs/specs/spark-settings-persistence.md)。
- **守卫与清理**：Spark 专树 `~/autostack/.wt/config-018`（零符号链接守卫通过）与 `~/autostack/plan-artifacts/plan-018` 已清理。
- **诚实保留 `status: executing`**：12/12 外部阻断已全部交付并同步至 Windows（`missing-deliverables.json` 为 `[]`），但 W3a（`UI-278` 59 键）、W3b（`OS-102` 120 键）及 Aunix H4 终态回执尚未正式入账总账（当前仍为 94 通过 / 1 已批准不适用 / 0 失败 / 179 待验），按 §5.3/§5.4 未闭项不得冒签。

#### T-04 增量 15 · 2026-12-21 W3a（UI-278 归档）59 键入账与 Man-008 外部关闭

- **脚本与反控（`D:/autostack/plan-artifacts/plan-1401/auto-lang/r01/delta15/ingest15.py`，`0.0049s`）**：基于 `delta12/actual.csv`（`c18b3e54…`）全量保留 274 键并逐键核对归档 [UI-278](../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md)（SHA-256 `8bec35e6…`）、[report](../../../auto-ui/docs/reports/plan-278.md)（`357ecdd7…`）与归档 [Man-008](../../../auto-man/docs/plans/008-install-windows-winget.md)（`ae96c18d…`，`auto-man@7178718`）。**7/7** 副本反控拒绝（重复键、缺键、换键、通过无证据、非法状态、未闭首败标通过、不适用无依据）。`delta15/actual.csv` SHA-256 `d655ee4ce1922371c49916202de10c89d0494b75311d6acdbafdd64f81f57ea1`。

| 分线 | 通过 | 已批准不适用 | 失败 | 待验 | 说明 |
|---|---:|---:|---:|---:|---|
| W1（[1399](archive/1399-m35-windows-language-aac-acceptance.md)） | **47** | 0 | 0 | 0 | `@3d0aafb620` 全部闭合；`1413-W` **通过** |
| W2（[1400](archive/1400-m35-windows-native-abi-acceptance.md)） | **47** | **1** | 0 | 0 | `@3d0aafb620` 全部闭合；B10 已批准不适用 |
| W3a（[UI-278](../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md)） | **42** | **2** | 0 | **15** | 42 项通过（含 C01 29 入口静态核对、`T-10`/`T-11` 修复与 `Man-008` 佐证；披露 `T-08` 用户豁免、`DEBT-024/025`）；2 项已批准不适用（`r5` 100% DPI、`UI-279` Spark 专属）；15 项未在 `UI-278` 实跑诚实保留 `待验` |
| W3b（`OS-102`） | 0 | 0 | 0 | **120** | 等另一 agent 推进中的 `OS-102` 与 Aunix H4 回执 |

- **合计 274 键：136 通过、3 已批准不适用、0 失败、135 待验**。
- **独立外部项 `Man-008` 已归档（7/7，`auto-man@7178718`）**：闭合 `D05-W` 的 WinGet 真实安装/升级/卸载/恢复侧（`47/47 PASS`、`jqlang.jq` 1.8.1→1.8.2→卸载、用户数据 SHA-256 逐字节一致）；不并入 W4。
- **诚实保留 `status: executing`**：待 `OS-102` 交齐 W3b 120 键与现场 H4，并由用户裁定上述 15 项 W3a `待验`（`UI-278 r6` 覆盖缺口、Windows Notes/Explorer/rqhost 等未实跑项）后再推进 T-06～T-08。

#### T-04 增量 16 · 2026-12-21 OS-102 r08（正式 H4 + W3b 120 键入账）

- **脚本与反控（`D:/autostack/plan-artifacts/plan-1401/auto-lang/r01/delta16/ingest16.py`，`0.0136s`）**：基于 `delta15/actual.csv`（`d655ee4c…`）并入 `OS-102` `r08/w3b-keys-r08.csv`（`ac28440c…`）与正式最小双代 H4 收据 `r08/h4-receipt.json`（`d3c11c2e…`）。**7/7** 副本反控拒绝。`delta16/actual.csv` SHA-256 `bd1b0b4ba468934273bec8fac3564ef8362b9b5b2e49699af59b2b5892ba69aa`。

| 分线 | 通过 | 已批准不适用 | 失败 | 待验 | 受阻 | 说明 |
|---|---:|---:|---:|---:|---:|---|
| W1（[1399](archive/1399-m35-windows-language-aac-acceptance.md)） | **47** | 0 | 0 | 0 | 0 | `@3d0aafb620` 全部闭合；`1413-W` **通过** |
| W2（[1400](archive/1400-m35-windows-native-abi-acceptance.md)） | **47** | **1** | 0 | 0 | 0 | `@3d0aafb620` 全部闭合；B10 已批准不适用 |
| W3a（[UI-278](../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md)） | **42** | **2** | 0 | **15** | 0 | 见增量 15（披露 `T-08` 豁免、`DEBT-024/025`） |
| W3b（[OS-102](../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md) r08） | **37** | **2** | 0 | 0 | **81** | 正式 H4 收据 `d3c11c2e…` 已签（`T-05`/`T-06` 闭合）；`auto-man-install` 来宾 `3/3 + 19/19`；`rqhost` 严格隔离；81 项按 5 桶诚实保留 `受阻`（`v09_host_rebuilt_awaiting_seal_ruling: 8`、`v09_language_bundle_delta: 17`、`auto_man_nix_adapter_pending: 2`、`c01_debut_residual: 4`、`c01_post_debut_24_apps: 50`） |

- **合计 274 键：173 通过、5 已批准不适用、0 失败、15 待验、81 受阻**。
- **诚实保留 `status: executing`**：待裁定上述 W3a 15 项 `待验` 与 W3b 81 项 `受阻`（及 `OS-102` `T-10` 独立复审）后推进 T-06～T-08；**正式最小双代 H4 已就绪，可解锁下游 `OS-106`（D04）启动准备**。

**2026-12-22 · [排期同步](../design/strategy/v06-m3-m35-execution.md)**　责任仓进度仍为 2/8。W1、W2、W3a、W3b 已归档。[OS-102 的 T-11](../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md#L472) 已交增量 18。接手时按 271 键原分派追到 274 键，复核 actual.csv 的 206 通过、53 已批准不适用、0 失败、15 待验、0 受阻和 H4。增量 16 的 81 个受阻键已有后续结果。Win 仍须核 W3a 的 15 个待验键和候选变更。非首发 89 行是 Spark 原台账移交 M8 完成后的范围，不抵扣这 15 键。S5b-K 由 OS-111 独立交 1420。本条只登记来源，未在 Spark 代签或改写原始收据。 本次未执行，既有验收要求与进度不变。

#### T-04 增量 17 · 2026-12-21 OS-102 r09 入账（Win→Aunix x86-64 交叉编译与非首发 24 应用延后裁定）

- **脚本与反控（`D:/autostack/plan-artifacts/plan-1401/auto-lang/r01/delta17/ingest17.py`，`0.0041s`）**：基于 `delta16/actual.csv`（`bd1b0b4b…`）并入 `OS-102` `r09/w3b-keys-r09.csv`（`fac4e4ec…`）与 `r09/reconcile.json`（`cd596c3c…`）。**7/7** 副本反控拒绝。`delta17/actual.csv` SHA-256 `c46b2c7d3a7418d365115911963501719f609612d5e5b78ea1aa5ae0057f9be0`，`delta17/ingest.json` `15649fbe709f6e22ceaded6b84620f33a0fac9f9dc012893a6890db189fa98ab`。
- **裁定边界记录**：2026-12-21 用户裁定 #1 批准 Win→Aunix x86-64 交叉编译（**Spark→Aunix ARM64 交叉编译仍须在 `OS-105`/`S5b-K` 独立验证，不被豁免**）；裁定 #2 将非首发 24 款应用延后至 M8 完成后再发（48 条单应用 C01 键转 `已批准不适用`，保留 2 条 C01 汇总键）。

| 分线 | 通过 | 已批准不适用 | 失败 | 待验 | 受阻 | 说明 |
|---|---:|---:|---:|---:|---:|---|
| W1（[1399](archive/1399-m35-windows-language-aac-acceptance.md)） | **47** | 0 | 0 | 0 | 0 | `@3d0aafb620` 全部闭合；`1413-W` **通过** |
| W2（[1400](archive/1400-m35-windows-native-abi-acceptance.md)） | **47** | **1** | 0 | 0 | 0 | `@3d0aafb620` 全部闭合；B10 已批准不适用 |
| W3a（[UI-278](../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md)） | **42** | **2** | 0 | **15** | 0 | 见增量 15（披露 `T-08` 豁免、`DEBT-024/025`） |
| W3b（[OS-102](../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md) r09） | **47** | **50** | 0 | 0 | **23** | 正式 H4 `d3c11c2e…` 已签；`auto-man` `nix_adapter` `8/8`（`f990b4c`，`3ae143b8…`）与 `elf03_twin` `1/1`（`1e56d1d6…`）闭合；`+8` V-09 同源重建转 `通过`、`+48` 非首发应用转 `已批准不适用`；剩余 `23` 项诚实保留 `受阻`（`v09_language_bundle_delta: 17`、`c01_debut_residual: 4`、`c01_aggregate_debut_pending: 2`） |

- **合计 274 键：183 通过、53 已批准不适用、0 失败、15 待验、23 受阻**。
- **诚实保留 `status: executing`**：待补齐剩余 W3b 23 项（17 项语言包增量 + 4 项 Launcher/Explorer 现场 + 2 项 C01 汇总）、W3a 15 项 `待验` 裁定及 `OS-102` `T-10` 独立复审后再推进 T-06～T-08。

#### T-04 增量 18 · 2026-12-21 OS-102 r14 终态入账并归档（W3b 120 键清零闭环）

- **脚本与反控（`D:/autostack/plan-artifacts/plan-1401/auto-lang/r01/delta18/ingest18.py`，`0.0052s`）**：基于 `delta17/actual.csv`（`c46b2c7d…`）并入归档 [OS-102](../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md)（`auto-os@d7ce72e`，独立复审 `520d19b8` `PASS WITH NOTES`）的 `w3b-keys-r14.csv`（`4353a155…`）、`reconcile.json`（`bc580ae9…`）、`corpus-audit.json`（`308a7d6b…`）及正式最小双代 H4 收据 `h4-receipt.json`（`d3c11c2e…`）。**7/7** 副本反控拒绝。`delta18/actual.csv` SHA-256 `8b57c2f5467ce88496e95322c997f2cbb2f4e9e86523d97846427c6842a9b936`，`delta18/ingest.json`（同目录）。
- **W3b 闭环摘要**：`/4` 公共阶段与标准库 `hello 4/4`、`discover 11/11`、`tests 11/11`、`repl 2/2`、`stdlib 17/17`；`/3` `pilot 6/6`（错摘要/篡改副本 `NEG_A/B_RC=2` 拒收后回退正本 `POS_RC=0`）+ `lang-01..12` **2,174/2,174（2,059 PASS / 115 声明 SKIP / 0 FAIL，`lang-12` `r1` 冷 `torch` 墙钟超时已保留并经 `r2` 122/122 重放）**；首发五款全部核验（Explorer r13 用户确认正常、Launcher r12/r13 拉起应用且 `auto-ui@9263a5d1f` 修复图标前缀，视觉复检留待 `OS-106`/`OS-108` 集成镜像）。**Spark→Aunix ARM64 交叉编译（`OS-105`/`S5b-K`）不被豁免。**

| 分线 | 通过 | 已批准不适用 | 失败 | 待验 | 受阻 | 说明 |
|---|---:|---:|---:|---:|---:|---|
| W1（[1399](archive/1399-m35-windows-language-aac-acceptance.md)） | **47** | 0 | 0 | 0 | 0 | `@3d0aafb620` 全部闭合；`1413-W` **通过** |
| W2（[1400](archive/1400-m35-windows-native-abi-acceptance.md)） | **47** | **1** | 0 | 0 | 0 | `@3d0aafb620` 全部闭合；B10 已批准不适用 |
| W3a（[UI-278](../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md)） | **42** | **2** | 0 | **15** | 0 | 见增量 15（披露 `T-08` 豁免、`DEBT-024/025`） |
| W3b（[OS-102](../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md) 已归档） | **70** | **50** | 0 | 0 | **0** | **`11/11` 已归档（`auto-os@d7ce72e`）**；正式 H4 + `/4` + `/3` 2174/2174 全部闭合；遗留 `OS102-B09A-MEDIA-RQ-RESIDUAL`、`B07A-S5BA-LAUNCHER-EXPLORER`（收窄至图标视觉复检）与 `OS-105`/`S5b-K` |

- **合计 274 键：206 通过、53 已批准不适用、0 失败、15 待验、0 受阻**。
- **诚实保留 `status: executing`**：W1/W2/W3b 三线均已归档清零，**仅余 W3a（`UI-278`）15 项 `待验` 键待用户裁定**后即可进入 T-06～T-08 完成 W4 签收。

#### T-04 增量 19 · 2026-12-21～22 W3a 15 项 `待验` 补跑 Windows 实测（14 通过、1 仍待验）

用户裁定补跑 Windows 实测。材料区 `D:/autostack/plan-artifacts/plan-1401/auto-lang/r01/delta19/`，采用版本 auto-ui `9263a5d1fb`（锁 `44f468ee…`）、auto-os `d7ce72e4dc`（锁 `e2d0d897…`）、auto-notes `380ee2567b`、auto-explorer `851199c69`，真窗工具为独立 target 构建的 `auto-ui-tool.exe`（SHA-256 `38aa176243907fa9…`）。桌面解锁，会话 168 DPI。

- **脚本与反控（`delta19/ingest19.py`，exit 0）**：基于 `delta18/actual.csv`（`8b57c2f5…`）逐键替换 15 项，其余 259 行原样保留。**8/8** 副本反控拒绝（重复键、缺键、换键、非法状态、通过无证据、未闭首败标通过、未跑全腿的键标通过、无 Windows 实测证据标通过）。`delta19/actual.csv` SHA-256 `7428124bfb87962a5d21e01ce4b21187dff55aa8328c46fc365ffee88271a241`，`ingest.json` 与 `evidence-sha256.json` 同目录。

| 分线 | 通过 | 已批准不适用 | 失败 | 待验 | 受阻 | 说明 |
|---|---:|---:|---:|---:|---:|---|
| W1（[1399](archive/1399-m35-windows-language-aac-acceptance.md)） | **47** | 0 | 0 | 0 | 0 | `@3d0aafb620` 全部闭合；`1413-W` **通过** |
| W2（[1400](archive/1400-m35-windows-native-abi-acceptance.md)） | **47** | **1** | 0 | 0 | 0 | `@3d0aafb620` 全部闭合；B10 已批准不适用 |
| W3a（`UI-278`） | **56** | **2** | 0 | **1** | 0 | 本轮 14 项由 `待验` 转 `通过`；`Notes-009` 仍 `待验` |
| W3b（[OS-102](../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md)） | **70** | **50** | 0 | 0 | 0 | 已归档，本轮未动 |

- **合计 274 键：220 通过、53 已批准不适用、0 失败、1 待验、0 受阻**。

**逐项 Windows 实测摘要**（完整证据串见 `actual.csv`）：

- **Aunix/旧包脚本与启动隔离（5 项，全通过）**。`plan276` 2/2、`plan251` 3/3、`linux_package` 1/1；auto-os `ace_host` 9/9；用真实 `ui-desktop.exe` 跑 `--launch-installed` 正反矩阵 **19/19**（发行状态三态、重复 `signature_status` 原始字节、桌面项 Engine/Exec 改动或重复、ELF 篡改/缺失/AARCH64/MZ、未知旗标均 rc 1 且未 spawn，正包 rc 0，Windows 上 spawn Aunix ELF 被 os error 193 拒）。OS-100 回退演练在隔离副本上做两遍且结果一致：上一版候选 `.auto/ace-candidate`（2026-12-10）→ 当前构建 → 回退，六次真桌面启动均出现 “AutoOS Desktop”、采样存活不挂、`WM_CLOSE` rc 0，末态哈希逐件等于旧候选，源目录与真实 `desktop-storage.json` 未动。
- **旧包/预制入口（4 项，全通过）**。旧 plan-153 sysroot 经 `aunix_sdk.py verify` 得 rc 2 `[legacy_metadata]`，旧元数据未被升格；三脚本 `--help` rc 0 且旧参数保留；`test_aunix_sdk` 13/14、`test_build_aunix_a2r_package` 9/11、`test_aunix_batch` 6/7（红项见下）；`plan271` 3/4。
- **rqhost 真窗（3 项，全通过）**。真 rqhost 守护 + 命名管道 + 真 Counter 窗：缺宿主 rc 1、5.3s、本地窗 0；`ArrowUp` 绑定分发 `Inc`；“切换明暗” CJK 字形正常、首帧 0.659s（Spark 修复前为 10.3s 卡顿）；双实例甲改主题与计数时乙不变，关甲后宿主存活、乙继续接收输入；强制杀宿主后乙 0.093s 内 `host lost → exit` rc 0 且无“末窗关闭”日志；同名第二代重开为新 PID、仅自身事件、无旧事件重放；A/B/A “加号再上键” 得 012/023/012。
- **Explorer 与 Notes 真窗（2 项通过）**。真实 auto-explorer 两模式 `engine=package`（official 包由 UI 展开），`Tick` 分发成立，零 `checked widget result does not match its cell`；真实 Notes 的 AV 独立窗与 rq 窗均 rc 0，`inbox.db` 建于隔离目录且 `quick_check=ok`，真实 `%APPDATA%` 未变。

**首红与归因（均保留）**

- `plan271 v04_v06` 在 Windows 断言红：四次 `launch-dev` 均非零退出且零 spawn，但错架构一例的 stderr 是宿主门 `host must be linux/aarch64` 而非测试期望的 `EM_AARCH64`。按平台归因记通过，**交 auto-ui 把该断言按宿主条件化**。
- 三组 Python 套件共 4 处建符号链接报 `WinError 1314`（本机无符号链接特权），环境归因，不充 PASS。`test_build_aunix_a2r_package::test_03` 在 Windows 走旧入口时抛 `FileNotFoundError` 而非 `ValueError`，仍是 fail-closed，记为发现。
- `ace_host` 的 `p099_linux_pkg_matches_real_b03_counter_and_all_10_mutations` 因 `plan-artifacts/plan-251` 已不存在而**静默跳过**（显示 ok），真包十变异矩阵本轮未核。

**过程失误与自纠（如实记录）**

- 首批 `cargo test -p auto-ui-tools` 在主检出因 2 个他人启动的 `auto-ui-tool` 进程占用 exe 而 `failed to remove file`，零执行，不计；未终止他人进程，改在独立 target 重建。
- rq 首轮经 AutoMan 启动器启动：工具在 Windows 上设计性拒绝 `--av-window`（“supported only on Linux AV sessions”）并移除 `AUTO_UI_AV_WINDOW=rq`，“缺宿主”一格实际开了本地独立窗，作废；改走桌面宿主派发用的 `auto-ui-tool --internal-vm-exec-ace`。合成鼠标消息只有在 rqhost 窗口为前台时才到达（按键不受影响），驱动据此修正。
- Notes 合并后端首红两处，均为环境：auto-notes 主检出有 2026-11-06 的陈旧 `rust-workspace/` 成员（继承 `auto-lang-core` 而新工作区清单不再声明），已移走并重新生成；隔离 profile 使 `sccache` 无配置目录，且 cargo 把失败探测缓存在 `auto-lang/target/generated-consumers/f3f98a9e/.rustc_info.json` 反复重放，已删除该缓存并让驱动保留真实 `USERPROFILE`（Notes 自身不读它）。
- 并行会话于 23:42:58 起在 auto-lang 主检出未提交修改 `crates/auto-text-core/src/rope.rs`（+600 行，stable 下 `windows_by_handle` 编不过），打断最后一步工具重链；此前已编出的测试与 23:39 的 `auto-ui-tool.exe` 不受影响，本案未触碰该改动。

**仍待验（1 项）与交办**

- `Notes-009 / Windows Notes 实窗与服务` 保持 `待验`：预期含“HTTP”与“输入边界”，本轮**未跑**独立 HTTP 服务进程腿（`notes-service` + `AUTO_HTTP_PORT`）、中文组合输入、写失败终态经 UI。已跑部分（双模式真窗、目录边界、拒写不回退与恢复）入证据串。
- 交 auto-os：坏 B（篡改 `auto-ui-tool.exe`、清单未重打）经 `--ace-launch 002-counter --ace-evidence` 的实件拒绝**不可分辨**——有效 B 与旧候选 A 的对照同样 rc 1（`002-counter` 未入坞，`state: null`），该入口在隔离候选目录下的前提待责任仓说明。
- 交 auto-notes / auto-ui：拒写时窗口为普通空状态、无可见失败提示（读路径）；两帧中侧栏 “No matching notes” 在左缘被裁切；旧生成成员与新工作区清单的依赖漂移。
- 边界：旧 Windows 交叉全量出包（264 `probe`、265 zig 链接）本轮未重跑；全量批次需 Spark X1+X2 输入。

- **诚实保留 `status: executing`**：274 键中仅 `Notes-009` 一项 `待验`；另请用户确认 `plan271` 一项按平台归因记通过的口径。之后进入 T-05～T-08。

#### T-04 增量 20 · 2026-12-22 `Notes-009` 余腿补跑（仅余真实输入法组合输入）

- **脚本与反控（`r01/delta20/ingest20.py`，exit 0）**：基于 `delta19/actual.csv`（`7428124b…`）只更新 `Notes-009` 一行，其余 273 行原样保留。**7/7** 副本反控拒绝。`delta20/actual.csv` SHA-256 `3a202b75f3af5280809f12b2fa00145331987c1446ffe75ae27dbc519de592f7`。
- **独立 HTTP 服务进程腿 · 通过**。把同源生成的服务源（`auto-notes-30db9907-back/src/main.rs`，与 Spark 记录的十个服务源文件同源）在材料区副本里加一个 bin 目标，编成 `notes-http.exe`（SHA-256 `51e79eca…`）。`verify_spark_notes.py` 的 Windows 移植版（只替换二进制校验、监听归属、ACL 拒写与缺省目录四处）在 `override` 与缺省 `APPDATA` 两模式各起两代服务，全部通过：健康检查 `notes.fpack/1`、监听归属本进程、目录身份、创建修订 1、Todo 不可达报 `service_unreachable`、ACL 拒写报 `storage_unavailable` 且无回执、恢复后原意图重试得修订 2、重放判 `replayed`、异文同号判 `request_conflict`、修订 3、重启后读回与搜索「溪流」、附件跨代一致、全目录仅一库。
- **真窗拒写、重试、重开 · 通过**。真实 Notes 独立窗里新建笔记、正文输入「青山」存为修订 2，再改为第三稿；对私有数据目录与库文件加 ACL 拒写后点一次 Save，窗口显示 “Unsaved changes”、红字 “Save failed. Retry or discard.” 与 Discard，**完整草稿保留**，落盘仍是修订 3；解除后只再点一次 Save 得修订 4，且只新增一条回执 `ui-edit-4`；关窗后新进程重开同一目录显示原标题与正文，没有第二份库；搜索负控显示 “No matching notes”。
- **仍待验的唯一残项**：中文是经 Unicode 字符通道（`WM_KEYDOWN VK_PACKET` + `WM_CHAR`）输入并持久化的，**真实输入法的组合（预编辑、提交）没有验**。本机装的是第三方输入法，本案没有驱动它。W3a 交接行原文要求「验证中文组合输入」，这一腿需要用户裁定：接受字符通道证据，或由用户用自己的输入法手工输入一次。
- **观察（交 auto-notes / auto-ui）**：标题框与搜索框在逐字符输入时只保留最后一个字符（「中文笔记」→「记」，「溪流」→「流」），正文编辑器正常保留全部字符。仅在合成输入下出现，真实键盘下是否如此待责任仓判断。
- **合计仍为 274 键：220 通过、53 已批准不适用、0 失败、1 待验、0 受阻**；W3a 为 56 通过、2 已批准不适用、1 待验。
- **输入法腿补试（2026-12-22，未成）**：本机为 Rime/Weasel。以真实按键事件向 Notes 窗口输入拼音 `qing`/`shan` 并送空格，窗口无预编辑、无候选、无字符落入；按 Shift 切换中英后重试结果相同。原因未定位（窗口为前台、线程键盘布局为 zh-CN、`ImmGetContext` 返回空上下文），不判产品失败也不计通过。`Notes-009` 仍 `待验`，等用户裁定。

#### T-03 · 2026-12-22 冻结候选登记（补记）

各线实测所采用的版本与锁（SHA-256 前 16 位），作为 W4 的冻结候选；之后的合入按 §5.3 单列增量。

| 仓 | 采用提交 | 锁 |
|---|---|---|
| auto-lang | W1/W2 `3d0aafb620`（产品内容）；簿记推进至 `6eb0a3c92c`，仅文档 | `5808a67e99459d71` |
| auto-ui | `9263a5d1fbbdd6de97a6d0474b464210db694687` | `44f468eee5636feb` |
| auto-os | `d7ce72e4dcea0e0ea31be033990e305b671e1341`（W3a、W3b 实测点） | `e2d0d8979d85d990` |
| auto-notes | `380ee2567b08c214a8f1ab25700442587fae67c9` | 无工作区锁 |
| auto-explorer | `851199c696e2dacf534e088e370814206f9861dd` | 无工作区锁 |
| auto-man | `f990b4c961cef8102db982eb4aa073b39400d3df` | `078e1772a723ddc3` |
| auto-web | `41f490cdd042780b0a4993866b3e84c43fd2922d` | `60ecc7e0852c1e8f` |
| auto-down | `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9` | 无根工作区 |

- 真窗工具：`auto-ui-tool.exe` SHA-256 `38aa176243907fa9…`（auto-ui `9263a5d1fb`，独立 target 构建）；Notes 独立服务 `notes-http.exe` `51e79eca…`（同源生成服务源）。
- 增量规则：生产代码、运行库、工具、锁、注册条件、预期或消费者变了，先作废受影响记录再由对应 W 线补验；纯文档提交不触发。
- 登记时的增量核对：auto-os 主线已到 `55034339fd`，相对实测点 `d7ce72e4dc` 的非文档差异为 0（仅 OS-107 文档）。auto-lang 工作区 `crates` 干净，`rope.rs` 最近提交 `f5e9ace05c` 早于本案。
- 回退入口：语言按原锁与预制恢复 `cargo t <组>`；桌面回上一版 Windows 候选 `auto-os/.auto/ace-candidate`（`ui-desktop` `337f90d5…`，本轮回退演练已实证可启动）；隔离数据一律用 `AUTO_VM_STORAGE_FILE`、`NOTES_DATA_DIR`、`APPDATA` 指向私有目录。
- **诚实保留 `status: executing`**：等用户就 `plan271` 口径与 `Notes-009` 输入法残项作出裁定后，进入 T-05～T-08。

#### T-05 / T-06 · 2026-12-22 交办与待审结论

- **T-05 交办**（均已在增量 19、20 的证据串与本节具名，归档来源不重开）：auto-ui —— `plan271 v04_v06` 断言按宿主条件化；Notes 标题框与搜索框逐字输入只留末字；旧生成成员与新工作区清单的依赖漂移。auto-os —— `--ace-launch` 在隔离候选目录下对有效候选同样 rc 1 的前提。auto-notes —— 拒写时读路径无可见提示、侧栏文字左缘裁切。本轮没有需要责任仓修复后回填的产品失败；`Notes-009` 的输入法腿与 `plan271` 口径是裁定项，不是修复项。
- **T-06 待审结论（Windows 原生 + Aunix x64 候选对账）**：候选为 auto-lang `3d0aafb620`（W1/W2）、auto-ui `9263a5d1fb`、auto-os `d7ce72e4dc`、auto-notes `380ee2567b`、auto-explorer `851199c69`。274 键中 220 通过、53 已批准不适用、0 失败、0 受阻、**1 待验**。回退入口：语言按原锁与预制恢复 `cargo t <组>`，桌面回上一版 Windows 候选 `.auto/ace-candidate`（`ui-desktop` `337f90d5…`，本轮回退演练已实证可启动）。**尚不能签**：`Notes-009` 的输入法组合腿与 `plan271` 口径待用户裁定。

#### T-07 · 2026-12-22 独立复审 · PASS WITH NOTES（无阻断项）

独立复审代理只读复核，报告 `r01/delta20/independent-review.md`。重算 delta18/19/20 三份总账哈希与分线计数，全部与计划一致；274 键集合在 delta18→delta20 间不变，状态变化恰为 14 个 `待验`→`通过`，其余 259 行逐字节未动；抽查 `os-matrix` 19/19、`rq/analysis`、回退演练、Explorer、`plan271` 日志、HTTP 服务两份日志、三份库快照，均支持台账引用的数字；37 条证据哈希重算零不符；`ingest20.py` 在临时沙箱重放得到相同的总账哈希。十项非阻断 notes 已处置：
- `ingest20.py` 把摘要误写进 `delta19/ingest.json`，覆盖了增量 19 的记录——已改输出路径并重跑两份脚本，两份 `ingest.json` 各自归位，总账哈希不变（`7428124b…`、`3a202b75…`）。
- 两处证据清单路径漂移（`controls.json`、`notes-http.exe`）已归位；库快照改名为 `ui-db-before-draft3` / `ui-db-after-denied-save`，以免误读为“拒写前后应相同”——两者之差是拒写施加前已合法提交的第三稿，拒写本身的证据是拒写期间零新增回执、解除后恰增 `ui-edit-4`。
- 台账里 `063396e0` 一行的括注「ace_host 9/9」不携带 p099 真包腿静默跳过的事实，以本节「首红与归因」所记为准。
- `validate()` 对「通过→失败」变异本身不设防，由同脚本的总量断言拒绝且不落盘；下次修订清单脚本时把状态不变量下沉进 `validate()`。
- 另一条信息项：120 行 W3b 与 35 行 W3a 的 `lock_sha256` 为空，系沿用 delta18 之前的旧状态，非本轮引入。
- 复审时 auto-lang 主检出的 `rope.rs` 未提交改动已不在工作区，`crates` 干净。

#### T-08 · 2026-12-22 裁定入账、冻结后差额与收尾（W4 签收）

**裁定（用户，2026-12-22）**

- `plan271` Windows-native 键：`launch-dev` 只是 `spark-arm64-dev` A2R 包的启动命令（plan271 原文强校验 `linux/aarch64` 宿主、只在 Spark 原生实施），Windows 上无需支持，拒宿主是预期行为——**平台归因记通过，直接收口**。
- `Notes-009` 输入法组合腿：用户本人在真实 Notes 窗口用本机输入法完成拼音组合并确认通过——**记通过**（用户口头确认，无脚本截图；窗口由本计划分组自建工具 `8e4bfd0625aa…` 拉起，语言源与 web 源同取 `lang-1401` 分组，私有数据目录隔离）。

**入账（`r01/delta21/ingest21.py`，exit 0）**：基于 `delta20/actual.csv`（`3a202b75…`）只改两行，其余 272 行原样保留；**5/5** 副本反控拒绝（重复键、缺键、非法状态、空证据通过、带未闭首败通过）。**终账 274 键：221 通过、53 已批准不适用、0 失败、0 待验、0 受阻**；分线 W1 47/0、W2 47/1、W3a 57/2、W3b 70/50。终账 `actual.csv` SHA-256 `80a0bddd1d5db8927fa31524d7ec7a31238daa2ab21c5cc3b6c337b9e47ee084`。

**冻结后差额（T-03 登记之后）**

- 责任仓产品代码：无影响本案记录的增量。auto-os 主线与 auto-lang 簿记推进均为文档；`auto-ui` 仍为 `9263a5d1fb`。
- 真窗工具身份核对：冻结哈希 `38aa1762…` 指向 `r01/delta19/ui-target/debug/auto-ui-tool.exe`（12-21 23:39 自主检出源码的独立 target 构建，二进制内不含其他分组路径），文件仍在且哈希一致，delta19/20 的实测脚本用的正是它——**已入账证据不受影响**。
- 本轮操作失误（如实记录）：为用户手工验证拉起 Notes 时，误用了主检出共享的 `D:/autostack/auto-ui/target/debug/auto-ui-tool.exe`（今日 00:33 由其他会话自 `.wt/edit-034` 源码重编，现哈希 `6da0588b…`）。该工具的 `auto-web` 来源跟随**工具二进制所在的分组**而非语言源，与向上查找落在主检出的 `auto-lang` 各带一份 `auto-web-contract`，合并后端 `links` 冲突，共 6 次启动失败。改在本计划分组自建（`lang-1401/auto-ui` @ `9263a5d1fb`，补 `auto-web` @ `41f490c`、`auto-down` @ `48cd962` 兄弟仓；`lang-1401/auto-lang` 的 `crates` 与 master 一致）并把语言源与 web 源同指该分组后启动成功。这 6 次失败不计产品失败，也不改已入账证据。

**接收范围与登记**

- W4（Windows 原生 + Aunix x64 候选对账）**签收**：候选 auto-lang `3d0aafb620`、auto-ui `9263a5d1fb`、auto-os `d7ce72e4dc`、auto-notes `380ee2567b`、auto-explorer `851199c69`；274 键无一 `待验/受阻/失败`。
- 债务候选（已登记 `KNOWN-DEBT-AND-RISKS.md`）：Windows 无「打包 → 验包 → 从包启动」链路（仅开发态入口 `auto run` / `run-vm`）；Notes 标题框与搜索框逐字输入只留末字；auto-ui 工具的 web 源随二进制分组解析，跨分组共用 target 目录会静默串组；plan271 `v04_v06` 断言按宿主条件化。
- 材料清理：`D:/autostack/plan-artifacts/plan-1401/`（仅 `auto-lang/` 子目录，约 26 GB，含 `ui-target` 可删除缓存）按「merge 即全删」整目录删除，无具名持有；工作树 `D:/autostack/.wt/lang-1401/{auto-lang,auto-ui,auto-web,auto-down}` 经 `wt-guard.ps1` 核 clean 后移除，分支 `plan-1401-dev` 相对 master 无独有提交。


## 10. 待澄清事项

无上次基准或变基身份残缺时由该仓负责人提供实例、差异和重建链。范围变更须由对应负责人说明批准来源。无法确认时保持未签，不能让 Spark 重新打开所有历史计划。
