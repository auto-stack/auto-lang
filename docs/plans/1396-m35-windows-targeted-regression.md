---
plan_id: PLAN-1396
status: executing
feature_name: M3.5 D6 · Windows 定向回归请求与结果回签
author: [Codex]
created_at: 2026-12-19
updated_at: 2026-12-19
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case]
current_step: 3
total_steps: 7
---

# [PLAN-1396] M3.5 D6 · Windows 定向回归请求与结果回签

## 0. 变更摘要

**主开发机　Windows x64 MSVC。** Windows 主办，Spark 提供真实请求并核回执。设计先读 D0/D1，实际接件等 1392 定稿样单和 1393 已核 Windows 子集。与 1394、1395 并行。用户没有要求开通远程执行服务。

## 1. 目标

同一份获准请求能在空闲 Windows 机上完成一轮可审查的定向回归，结果由 Spark 复核。明确区分业务失败、环境阻塞、未执行和通过。保留人工入口，避免把任意外部输入当成命令。

## 2. 架构方案

Spark 本地生成请求 → 经已有获准渠道交 Windows → 本地核准指定计划、提交和集合 → 在已准备的同版干净专树执行一次 → 产生可复算回执 → Spark 对照原件验收。首版提供一次性命令，文件交接与执行分离。不增加网络监听、常驻轮询、任意命令、凭据保管、自动拉取或自动合并。

## 3. 技术栈

Python 3.11+ 标准库、PowerShell 7、Git、`cargo t`、已有 `scripts/fixed-tests.py` 与本地结果记录。保持 Windows 的 MSVC、CPU、内存、Job、截止和批量单实例纪律。

## 4. 需求分析与背景调查

依据 [D 路线](../design/strategy/v06-m35-delivery-roadmap.md#d6)、[主机判定](../design/83-spark-native-linux-and-arm64.md#spark-first)、[执行指南](../guides/m35-spark-execution.md#d-work)及[规范总览](../specs/overview.md)。规划基面为 auto-lang `8a3944214c`，开工先核主检出最新计划、实际采用提交及依赖，不能把规划时版本当执行结果。

依据 [D0](archive/1392-m35-spark-first-development-handoff.md)、[D1](archive/1393-m35-fixed-group-platform-audit.md)、[测试政策](../specs/auto-test-case/ace-test-policy.md) 和 [Q0](../design/81-q0-test-cost-and-daily.md)。目前固定入口有 `--select-only`、`--out`、`--prepare-only`、`--run-prepared`。`results.json` 会报告实际执行和内部结果。终态通过需核 gate_passed 与每一项，不能由外层 exit 0 推导。C 只在 Spark 与 Aunix 之间生效。没有 Windows 回执时继续用 D0 人工流程。

用户批准 D 路线和本批立项。分派执行后只写 auto-lang 的本案文件。主检出维护计划，其他仓只读。

## 5. 详细设计

### 5.1 准入与分工

拟增 `scripts/m35_windows_regression.py`、`scripts/tests/test_m35_windows_regression.py`。不要修改 Cargo 别名和原分组。按 D0 的 request/result 版本设计 `validate`、`run`、`verify-result` 三个一次性子命令，validate 和 verify-result 可在两端运行，run 限 Windows。Spark 按 D0 产出请求。有等价生产工具就复用，不重复一套调度器。

1. 信任根来自 Windows 本机已选干净专树和负责人独立确认的请求摘要、提交、锁、工具与组集合。请求正文只能选择本地已批准的候选，不能指定命令、路径、环境变量、shell、远端、仓库 URL、可执行文件或任意参数。已知字段逐型检查并拒绝重复键、未知版本、未知字段、空集合和重复项。限制为本仓、完整已核 HEAD、Windows MSVC 和新轮次。目标机标识与执行身份由本机实取。
2. 首例只接 `ace-syntax`，以 D1 的同版证据为准。追加组须逐项完成平台和工具审计。拒绝组合别名 all/ace、无参数、Linux/Spark、perf、ignored、UI 外仓、未批准的 case 和预制输入。禁止把 `--test-name` 等字符串作为组。分组定义或调用参数与批准快照不符即拒绝。不能自动把未知项过滤后继续。
3. 在本地确认的计划根内新建轮次。对路径逃逸、链接或 reparse point、已有请求号与异内容冲突做拒收。以独占创建防双重执行，同一请求有完整回执时只读复核。未完成、过期或异常退出时保留状态，先查进程与原结果，再由负责人给新尝试，不能并发补跑。

### 5.2 执行与回签

先核 Windows 空闲窗口、干净树、D0 输入摘要与平台。用固定 argv 数组和本地可信程序路径调用原驱动，不拼接 shell。显式使用受控新目录和固定组，保留既有 lease、资源限制、超时和子进程回收。执行前后核 HEAD 与实际输入，若发生漂移不得签原候选。选中、计划、归属和终态分别记录。对照 `selected_groups`、`config_sha256`、`invocations`、`results`、`gate_passed` 与子结果核每项必须执行的检查。

每次回执绑定 D0 的请求、实际提交、工具、配置、结果清单和真实退出码。写入新临时文件后同目录原子发布。业务失败保留原始证据；未启动保留空退出码；父进程结束但结果缺失、零执行或只有条件排除均不能通过。回传脱敏证据摘要与可复算必要字段，不上传整个 target。验证方要核原请求、独立摘要、原始报告和重试身份。禁止把回执内自报 PASS 作为唯一依据。

### 5.3 边界与回退

等候超时、机器忙、无法核准或缺依赖时交明确待验结果。允许隔离测试替身覆盖异常，无需真的终止他人任务。每次只执行已核准的一轮，Windows GUI、驱动、全量批量与发行受各自入口管理。关闭工具后原 `cargo t ace-syntax` 和 D0 手工回签仍可独立工作。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/fixed-regression-baseline-and-ownership.md` | 补 Windows 定向回签入口，明确执行授权、状态、失败及回退 | 不改变固定组本身的职责 | AC-01～03 |

设计与排期单列维护。实测后由本案负责人回填 [D 线](../design/strategy/v06-m35-delivery-roadmap.md#d6) 的状态、采用入口、版本和限制。正式采用或归档时再改链接，不能代签上游或其他平台。

## 6. 测试设计

**全部待执行。** 下表的预期来自既有合同或独立样本。拟增脚本在实现前不可用。留存首次失败、修复及重放，不以选中、零发现、未执行或条件排除代替通过。

| ID | 输入或操作 | 可核预期与反控 | 验收 |
|---|---|---|---|
| V-01 | 真实请求、静态预检 | 同版 ace-syntax 可选；无签核、错 SHA、错锁或错组全部在启动前拒绝 | AC-01 |
| V-02 | 非法字段和路径 | 未知字段、命令形字符串、绝对路径、上跳目录和重解析点替身被拒，不创建外部文件；Windows 不建立链接 | AC-01 |
| V-03 | 一次真实往返 | Spark 交请求，Windows 实际执行的用例数大于零，终态及耗时齐全，Spark 能按原件复核 | AC-02 |
| V-04 | 失败与虚假成功 | 用受控替身给父 exit 0 但内部失败、空执行、错 ID、缺结果和真实非零，均不能产生 PASS | AC-02 |
| V-05 | 争用与中断 | 同 ID 两次至多一次启动，重复回收不重启。中断不得发布半份成功回执；忙时保留待验 | AC-03 |
| V-06 | 恢复与隔离 | 旧请求不可换提交，改组不能借用旧回执，正常请求恢复且原入口仍可用 | AC-03 |

### 执行与复核

Windows 本案专树 `D:/autostack/.wt/lang-1396/auto-lang`，按仓规则登记 `D:/autostack/plan-artifacts/plan-1396/auto-lang/`。PowerShell 7 使用 `$P` 指向登记根下全新轮次，先核 Git 身份与机器空闲情况。

先核 `git status --porcelain`、`git rev-parse HEAD`、`rustc -vV`。下方 CLI 为拟实现合同，`$Request`、`$Digest`、`$Revision` 取自受信的 D0 交接两侧，不从同一请求反推。执行时每步检查退出码，负控用新目录。

```powershell
python -B scripts/fixed-tests.py ace-syntax --select-only
python -B -m unittest discover -s scripts/tests -p test_m35_windows_regression.py -v
$tool = 'scripts/m35_windows_regression.py'
$common = @('--request', $Request, '--sha256', $Digest, '--revision', $Revision, '--group', 'ace-syntax')
python -B $tool validate @common
if ($LASTEXITCODE) { throw 'request rejected' }
python -B $tool run @common --out "$P/attempt-01"
$runExit = $LASTEXITCODE
python -B $tool verify-result @common --result "$P/attempt-01/result.json"
if ($LASTEXITCODE -or $runExit) { throw 'inspect request, execution and receipt' }
```

Spark 用同版脚本 `python3 -B scripts/m35_windows_regression.py verify-result`，提供同一 request、sha256、revision、group 及独立回收的 result。验证模式不得在 Spark 启动 Windows 测试。保留只读预检和真实调用的差异。若涉及原测试基础设施，追加适用的 infra-fixed。

记录实际命令、完整提交、源码和配置摘要、宿主与目标、实跑键、发现与执行数、首次红、跳过、用时、清理和退出。重负载、批量测试及真实桌面互斥，优先复用同身份已验结果。固定组如有内部 check 或条件过滤，逐层核对。禁止为节省时间降低原样本、需求或预期。

## 7. 验收标准

| ID | 责任 | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、02 本机明确授权且无任意执行面。 |
| AC-02 | work | V-03、04 一次真实双机往返，失败不得冒充通过。 |
| AC-03 | work | V-05、06 互斥、重试、回退可核，原入口无改变。 |
| AC-04 | review | 独立核实入口参数、批准来源、真实运行和内部失败反控。 |
| AC-05 | merge | 在 Windows 冻结版本核专测和实际组，交两端使用说明、限制及手工回退。 |

## 8. 执行步骤

预定 `plan-1396-dev`，一案一实施树，复用已有获准树。禁止目录链接。另一端只验冻结候选。任务系统如有沿用以下 ID，逐项记录执行人、采用提交和证据。实施、独立复审、合入依次交接。

- [x] T-01 · work · 接 1392 样单和 1393 允许候选，先核原选择器、资源窗口与 Windows 身份（V-01，AC-01）。
- [x] T-02 · work · 接 T-01。实现只读 validate、路径和权限边界及负控（V-01、02，AC-01）。
- [x] T-03 · work · 接 T-02。实现 run、互斥、结果汇总和验证，先用替身覆盖失败与中断（V-04、05，AC-02、03）。
- [ ] T-04 · work · 接 T-03。在冻结候选上由 Spark 交件、Windows 实跑、Spark 复核，记录时间与结果（V-03，AC-02）。
- [ ] T-05 · work · 接 T-04。核重复、漂移和恢复，交 D2/D3/D7 的接入说明（V-05、06，AC-03）。
- [ ] T-06 · review · 接 T-01～05。独立按 AC-01～04 对实际差异、原始输出和反控复审，检查漏项、跨机身份、格式、告警与规范影响。缺项退回对应任务，§9 记录 reviewer 和冻结提交。
- [ ] T-07 · merge · 接 T-06。按 AC-05 核最终并集、回退与采用入口，沉淀已核规范，修归档链接。对账各机材料、仅保留具名未决项，按仓守卫清理工作树与分支。

## 9. 复审记录

2026-12-19 · stage: new · PLAN-1396 r1 · outcome: pass · next: work（T-01）。依据用户批准的 Spark First 分工及本案 §4～8 立项。仅完成静态规划核查。产品实测、跨机交接和独立复审均待执行。

2026-12-19 · stage: work · PLAN-1396 r1 · owner: Codex Windows · next: T-01。已核本地与 Spark 均无旧 1396 树或交接人。Windows master 在并行推进 1377 等工作，Spark 与 origin/master 已交付 D0（`e2a94093d648a4ba789a845863709030c283c296`），本案选这一双方均持有的主线提交为专树基面，仅将本案成果带回 Windows 主线。遵循已归档 1392 §9 及指南 §8.2 的排序去重 `binary::test` 逐行 LF 算法，重新交接请求原件，不复用旧分母和重建件。

2026-12-19 · stage: work · T-01～03 · next: T-04。Windows 专树 `D:/autostack/.wt/lang-1396/auto-lang`，分支 `plan-1396-dev`，候选 `8c61504fa51a3833fa1b987676d85aa642ac2ebe`。Spark 在 `~/github/.wt/lang-1396/auto-lang` 仅 detached 验证；两端 auto-down 均为 `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`。两端材料均按 plan-1396/auto-lang 登记。1393 只推荐 ace-syntax，1392 已给 Windows 实例，采用 1392 归档的 §8.2 公式。此次只批准上述候选及这一组。组表 `d7fd81e698a39e6c57a9ea58075ad8491e08a13eff0851ec574ea204a0390d10`，锁 `f5eecabe5c8764389f3123f00075d90bfb179ea9ad05818eb841aaf3ba2024c1`，固定驱动 `b8f680ed4ce655dfb30f6670b70427a77cc0d857d57b47686c20915769db263c`，Windows rustc 1.98.0 x64 MSVC 摘要 `1fb10dcd2dd67ff767f95bad0b2d205e34c03d0a346f60593f2cbc35abf4bf52`，cargo 1.98.0，nextest 0.9.138，Python 3.14.2。Spark Linux aarch64 rustc 1.100.1、nextest 0.9.154。两端按独立实现分别从 Git 复算 60 文件，均为 `199e189124eb58167a575ceb6a3b9138a42994209cc0fb976253aee7634a6c17`。旧 4998286250 输入在 grammar/Cargo.toml 被拒。

- Python 直接静态选择 exit 0；受限环境的 `cargo t --list` 和 `cargo t ace-syntax --select-only` 首次 exit 2，无诊断，按正常用户权限重放均 0，174 行、一次 nextest 调用、4 包，Windows Linux/WSL 腿按裁定排除。未改驱动、测试分组或别名，不扩跑 infra-fixed。
- 设计细化：SD-01 另用纯数据模块 `scripts/m35_windows_evidence.py` 以便跨机复核。独立核准增加 `--plan`、`--inputs-sha256`、`--rustc-sha256`，明确准备、回执与重试的独立摘要；固定输出为已登记根下的请求 ID，不能换另一个路径重跑。详见本案更新的固定回归规范。初轮离线专测 13/13（运行 0.621 s，整命令 0.973 s），含 17 个虚假成功反控，逐例见冻结验证。双机窗口分开核，Windows 16:18:59 见 1385 PID 17932、UI-276 PID 21352 等占用，Spark 16:26:39 见 1394 PID 2121518，均让行。

2026-12-19 · stage: work · T-04 接件。Spark 同版 `cargo t ace-syntax --prepare-only --timings` 及 `cargo t ace-syntax --out "$P/spark-syntax" --timings` 退出均 0。16:27:08 空闲后启动，准备 35.159 s（整命令 35.567 s），实跑 180/180，排除 0，组 2.459 s、驱动 2.488 s、整命令 2.715 s，Linux 分段与清理未单独观测。原报告 SHA-256 `aaf898cec2ed7ecfb5475d0c6d9e38e8f9e66a62346eb80dc710d03a351b692e`。发件前首次读报告的临时探针误读 Linux 空 meter，exit 1，未生成请求。核实 Linux 的 list/run 两个 exit 均为 0、180 个事件均为 ok、无遗漏及子检查失败后重放探针成功，未重跑组，不改变 Windows Job 要求。

Spark 取该组的调用字段和 D0 公式，`expected_test_count=180`，集合摘要 `7864038e6ad116505412e3b2c4c22b55707b3bae67e334f9c4ce351c559fe9d7`。首轮 `1396-r01` 原件独立登记 SHA-256 `3ec2443a265fff7ee6b6dd8ef3c82f6a71578ec3dbe04591471209b00e7abc85`，经原有严格 SSH 文件通道接件，Windows Get-FileHash 对齐，`validate` exit 0（0.462 s）。以原件分别替换授权提交、清单、组、请求摘要，再用临时副本换 runner、添加 command，逐例 exit 2（0.071176、0.070396、0.074946、0.075880、0.078322、0.075485 s），原件重放 exit 0（0.379514 s），合计 0.947313 s，未创建执行目录。

## 10. 待澄清事项

Windows 负责人决定本次允许的提交、组和窗口。无法独立确认时保持 BLOCKED，不自行放宽。若需无人值守常驻代理或额外网络权限，另行确认，不属于首版。
