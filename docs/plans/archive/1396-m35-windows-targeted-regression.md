---
plan_id: PLAN-1396
status: archived
feature_name: M3.5 D6 · Windows 定向回归请求与结果回签
author: [Codex]
created_at: 2026-12-19
updated_at: 2026-12-19
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-test-case/fixed-regression-baseline-and-ownership.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case]
current_step: 7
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

依据 [D 路线](../../design/strategy/v06-m35-delivery-roadmap.md#d6)、[主机判定](../../design/83-spark-native-linux-and-arm64.md#spark-first)、[执行指南](../../guides/m35-spark-execution.md#d-work)及[规范总览](../../specs/overview.md)。规划基面为 auto-lang `8a3944214c`，开工先核主检出最新计划、实际采用提交及依赖，不能把规划时版本当执行结果。

依据 [D0](1392-m35-spark-first-development-handoff.md)、[D1](1393-m35-fixed-group-platform-audit.md)、[测试政策](../../specs/auto-test-case/ace-test-policy.md) 和 [Q0](../../design/81-q0-test-cost-and-daily.md)。目前固定入口有 `--select-only`、`--out`、`--prepare-only`、`--run-prepared`。`results.json` 会报告实际执行和内部结果。终态通过需核 gate_passed 与每一项，不能由外层 exit 0 推导。C 只在 Spark 与 Aunix 之间生效。没有 Windows 回执时继续用 D0 人工流程。

用户批准 D 路线和本批立项。分派执行后只写 auto-lang 的本案文件。主检出维护计划，其他仓只读。

## 5. 详细设计

### 5.1 准入与分工

已交付 `scripts/m35_windows_regression.py`、`scripts/m35_windows_evidence.py` 及 `scripts/tests/test_m35_windows_regression.py`。不要修改 Cargo 别名和原分组。按 D0 的 request/result 版本设计 `validate`、`run`、`verify-result` 三个一次性子命令，validate 和 verify-result 可在两端运行，run 限 Windows。Spark 按 D0 产出请求。有等价生产工具就复用，不重复一套调度器。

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

设计与排期单列维护。实测后由本案负责人回填 [D 线](../../design/strategy/v06-m35-delivery-roadmap.md#d6) 的状态、采用入口、版本和限制。正式采用或归档时再改链接，不能代签上游或其他平台。

## 6. 测试设计

**执行情况见 §9。** 下表的预期来自既有合同或独立样本。留存首次失败、修复及重放，不以选中、零发现、未执行或条件排除代替通过。

| ID | 输入或操作 | 可核预期与反控 | 验收 |
|---|---|---|---|
| V-01 | 真实请求、静态预检 | 同版 ace-syntax 可选；无签核、错 SHA、错锁或错组全部在启动前拒绝 | AC-01 |
| V-02 | 非法字段和路径 | 未知字段、命令形字符串、绝对路径、上跳目录和重解析点替身被拒，不创建外部文件；Windows 不建立链接 | AC-01 |
| V-03 | 一次真实往返 | Spark 交请求，Windows 实际执行的用例数大于零，终态及耗时齐全，Spark 能按原件复核 | AC-02 |
| V-04 | 失败与虚假成功 | 用受控替身给父 exit 0 但内部失败、空执行、错 ID、缺结果和真实非零，均不能产生 PASS | AC-02 |
| V-05 | 争用与中断 | 同 ID 两次至多一次启动，重复回收不重启。中断不得发布半份成功回执；忙时保留待验 | AC-03 |
| V-06 | 恢复与隔离 | 旧请求不可换提交，改组不能借用旧回执，正常请求恢复且原入口仍可用 | AC-03 |

### 执行与复核

Windows 本案专树 `D:/autostack/.wt/lang-1396/auto-lang`，按仓规则登记 `D:/autostack/plan-artifacts/plan-1396/auto-lang/`。PowerShell 7 下先核 Git 身份与机器空闲情况，输出固定为登记根下的全新请求 ID。

先核 `git status --porcelain`、`git rev-parse HEAD`、`rustc -vV`。下方为采用的 CLI。`$P` 为已登记的 plan-1396/auto-lang 根，`$ID` 为获准轮次。计划、提交、请求、输入及 Windows rustc 摘要来自独立核准记录。准备与回签摘要分别来自受信的本机准备及执行记录。执行时每步检查退出码，负控用新目录。

```powershell
python -B scripts/fixed-tests.py ace-syntax --select-only
python -B -m unittest discover -s scripts/tests -p test_m35_windows_regression.py -v
$tool = 'scripts/m35_windows_regression.py'
$common = @('--request', $Request, '--sha256', $Digest, '--revision', $Revision,
            '--plan', 'PLAN-1396', '--inputs-sha256', $InputsSHA, '--group', 'ace-syntax',
            '--rustc-sha256', $RustcSHA)
python -B $tool validate @common
if ($LASTEXITCODE) { throw 'request rejected' }
cargo t ace-syntax --prepare-only --timings
if ($LASTEXITCODE) { throw 'prepare failed' }
# 核清单身份、工具与归档，记录 $PreparedSHA，再次确认窗口
python -B $tool run @common --out "$P/$ID" --prepared-sha256 $PreparedSHA --idle
$runExit = $LASTEXITCODE
python -B $tool verify-result @common --result "$P/$ID/result.json" --result-sha256 $ResultSHA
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
- [x] T-04 · work · 接 T-03。在冻结候选上由 Spark 交件、Windows 实跑、Spark 复核，记录时间与结果（V-03，AC-02）。
- [x] T-05 · work · 接 T-04。核重复、漂移和恢复，交 D2/D3/D7 的接入说明（V-05、06，AC-03）。
- [x] T-06 · review · 接 T-01～05。独立按 AC-01～04 对实际差异、原始输出和反控复审，检查漏项、跨机身份、格式、告警与规范影响。缺项退回对应任务，§9 记录 reviewer 和冻结提交。
- [x] T-07 · merge · 接 T-06。按 AC-05 核最终并集、回退与采用入口，沉淀已核规范，修归档链接。对账各机材料、仅保留具名未决项，按仓守卫清理工作树与分支。

## 9. 复审记录

2026-12-19 · stage: new · PLAN-1396 r1 · outcome: pass · next: work（T-01）。依据用户批准的 Spark First 分工及本案 §4～8 立项。仅完成静态规划核查。产品实测、跨机交接和独立复审均待执行。

2026-12-19 · stage: work · PLAN-1396 r1 · owner: Codex Windows · next: T-01。已核本地与 Spark 均无旧 1396 树或交接人。Windows master 在并行推进 1377 等工作，Spark 与 origin/master 已交付 D0（`e2a94093d648a4ba789a845863709030c283c296`），本案选这一双方均持有的主线提交为专树基面，仅将本案成果带回 Windows 主线。遵循已归档 1392 §9 及指南 §8.2 的排序去重 `binary::test` 逐行 LF 算法，重新交接请求原件，不复用旧分母和重建件。

2026-12-19 · stage: work · T-01～03 · next: T-04。Windows 专树 `D:/autostack/.wt/lang-1396/auto-lang`，分支 `plan-1396-dev`，候选 `8c61504fa51a3833fa1b987676d85aa642ac2ebe`。Spark 在 `~/github/.wt/lang-1396/auto-lang` 仅 detached 验证；两端 auto-down 均为 `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`。两端材料均按 plan-1396/auto-lang 登记。1393 只推荐 ace-syntax，1392 已给 Windows 实例，采用 1392 归档的 §8.2 公式。此次只批准上述候选及这一组。组表 `d7fd81e698a39e6c57a9ea58075ad8491e08a13eff0851ec574ea204a0390d10`，锁 `f5eecabe5c8764389f3123f00075d90bfb179ea9ad05818eb841aaf3ba2024c1`，固定驱动 `b8f680ed4ce655dfb30f6670b70427a77cc0d857d57b47686c20915769db263c`，Windows rustc 1.98.0 x64 MSVC 摘要 `1fb10dcd2dd67ff767f95bad0b2d205e34c03d0a346f60593f2cbc35abf4bf52`，cargo 1.98.0，nextest 0.9.138，Python 3.14.2。Spark Linux aarch64 rustc 1.100.1、nextest 0.9.154。两端按独立实现分别从 Git 复算 60 文件，均为 `199e189124eb58167a575ceb6a3b9138a42994209cc0fb976253aee7634a6c17`。旧 4998286250 输入在 grammar/Cargo.toml 被拒。

- Python 直接静态选择 exit 0；受限环境的 `cargo t --list` 和 `cargo t ace-syntax --select-only` 首次 exit 2，无诊断，按正常用户权限重放均 0，174 行、一次 nextest 调用、4 包，Windows Linux/WSL 腿按裁定排除。未改驱动、测试分组或别名，不扩跑 infra-fixed。
- 设计细化：SD-01 另用纯数据模块 `scripts/m35_windows_evidence.py` 以便跨机复核。独立核准增加 `--plan`、`--inputs-sha256`、`--rustc-sha256`，明确准备、回执与重试的独立摘要；固定输出为已登记根下的请求 ID，不能换另一个路径重跑。详见本案更新的固定回归规范。初轮离线专测 13/13（运行 0.621 s，整命令 0.973 s），含 17 个虚假成功反控，逐例见冻结验证。双机窗口分开核，Windows 16:18:59 见 1385 PID 17932、UI-276 PID 21352 等占用，Spark 16:26:39 见 1394 PID 2121518，均让行。

2026-12-19 · stage: work · T-04 接件。Spark 同版 `cargo t ace-syntax --prepare-only --timings` 及 `cargo t ace-syntax --out "$P/spark-syntax" --timings` 退出均 0。16:27:08 空闲后启动，准备 35.159 s（整命令 35.567 s），实跑 180/180，排除 0，组 2.459 s、驱动 2.488 s、整命令 2.715 s，Linux 分段与清理未单独观测。原报告 SHA-256 `aaf898cec2ed7ecfb5475d0c6d9e38e8f9e66a62346eb80dc710d03a351b692e`。发件前首次读报告的临时探针误读 Linux 空 meter，exit 1，未生成请求。核实 Linux 的 list/run 两个 exit 均为 0、180 个事件均为 ok、无遗漏及子检查失败后重放探针成功，未重跑组，不改变 Windows Job 要求。

Spark 取该组的调用字段和 D0 公式，`expected_test_count=180`，集合摘要 `7864038e6ad116505412e3b2c4c22b55707b3bae67e334f9c4ce351c559fe9d7`。首轮 `1396-r01` 原件独立登记 SHA-256 `3ec2443a265fff7ee6b6dd8ef3c82f6a71578ec3dbe04591471209b00e7abc85`，经原有严格 SSH 文件通道接件，Windows Get-FileHash 对齐，`validate` exit 0（0.462 s）。以原件分别替换授权提交、清单、组、请求摘要，再用临时副本换 runner、添加 command，逐例 exit 2（0.071176、0.070396、0.074946、0.075880、0.078322、0.075485 s），原件重放 exit 0（0.379514 s），合计 0.947313 s，未创建执行目录。

Windows 与 Spark 都使用 §6 实际参数。Spark 同版 `validate` exit 0（0.156 s），以同一已核请求执行非 Windows `run` 平台拒绝反控 exit 2（0.198 s），没有创建运行目录。

2026-12-19 17:32 +08 · stage: work · T-04 等 Windows 空闲窗口。16:28:38 接件后按 CIM 进程、父链、命令行和存活租约复核，1385、AutoGraphics、parser-014、DSH、m3-quality 先后占用。17:29:53 尚见 m3-quality 的 25620 正在准备 ace-a2x、ace-av、ace-abi、ace-adapters，另有 27612、8012、27012。无 1396 启动或回执，不计运行时间。只读确认工作树仍为冻结提交，原始请求、锁、四包源码、组表及固定驱动未漂移。

2026-12-19 · stage: work · T-04 Windows 实跑，Spark 回收待验。候选、工具和输入沿用上文。16:28:38 接件至 17:42:54 空闲约 74 分 16 秒（含交叉核查），`cargo t ace-syntax --prepare-only --timings` exit 0，普通 test profile，驱动 62.515 s，整命令 65.688492 s，12 个二进制，制备清单 `cfefacd17725c5d9c14377496dd60d724bef66bf6cb4743d828a8332eb2f61c2`，归档 `80bcb270ff6654334a02670a7437a51729f9c3d15c3b8e460a74bcf55c462432`。28 条告警均来自未改的 ace-core（2 条文档注释、3 条 import、3 条变量、2 条 mut、2 条可见性、16 条未用代码）。本案不改 Rust 或测试策略。

- 17:44:00 准备结束，因其他 rustc、m3-quality PID 28076 及 DSH PID 11640 活动，继续让行约 11 分 39 秒。17:55:39 全机检查和本树租约检查通过，按 §6 `run` 实际启动一次，exit 0，D0 结果 `1f7a20980cd14085a33b2122a301565dd07b18e66d06af887735ffb0cc7c2b60`，原始 `fixed/results.json` 为 138783 字节，SHA-256 `9d7f72734b59b0db9b0337b65755029d4ffb6d941a729ff13a9d38aa77755eb2`。固定驱动 3.639694 s，组 3.627482 s，发现 0.748177 s，执行 2.860347 s，D6 整命令 5.413294 s。计量峰值 809422848 字节，CPU 合计 13031.25 ms，并发峰值 20。租约已释放，清理未单独计时。
- nextest 枚举 183，按原表达式筛除 3 个 performance 项（artifacts 1、core 2），选中 180。六个 suite 通过 31+29+60+5+48+7，组内失败、跳过、未执行和排除均 0。gate_passed、child_validation.valid 均 true，无不完整子记录；list/run 与两层 Job 退出均 0。Windows `verify-result` exit 0（0.314625 s），重复 `run` exit 0（0.356355 s），原报告时间与摘要不变。`python -B scripts/m35_group_audit.py --receipt "$P/1396-r01/result.json" --out "$P/d1.json"` exit 0（既有 D1 工具直接消费 15.116966 s，非新增日常用例），接受同版 Windows ace-syntax 180，拒绝 0。
- 等待期间 Spark 工作区由 `~/github` 迁到 `~/autostack`。只读复核新根下同组专树、auto-down、登记材料、原请求、清单与原报告身份均一致。两端独立对排序后绑定输入、终态键和调用计划计算紧凑 JSON 摘要分别为 `51098d4a511c9fec964d294d3af9659ca7ac6550cd964ef27907a84374501f29`、`bf5b5d4b488394642288514dc820033b40e1a727d82efe3f97d0cfdafa9478cc`、`a78385bf3d53fa7d8d2478ebbb94fc658f0712f531997cdc6e5d8916695f1461`。Windows 回传动作经自动审批拒绝，因原始文件含机器名及专树路径，需要明确授权该目标和两份文件，未传送。以上对照不能替代 Spark 对 Windows 回执原件的验证。

冻结版 Windows 专测 `python -B -W error -` 通过 unittest 的 discover 加载 `scripts/tests/test_m35_windows_regression.py`，以 TextTestResult 从 startTest 至 stopTest 计时（含 setUp、退出清理，Python 3.14.2，无构建）。13/13，发现 0.120656 s，测试 0.482 s，整命令 0.684643 s，未跳过，无新增项超过 10 s。下列方法均属 `test_m35_windows_regression.Handoff`，均 PASS。

| 方法 | 判据 | 秒 |
|---|---|---:|
| test_busy_and_unapproved | 忙或缺窗口时不启动，BLOCKED 与 NOT_RUN 可区分 | 0.023593 |
| test_closed_schema | 重复键、命令、类型、别名和路径注入拒绝 | 0.038038 |
| test_d0_hash_and_expected_set | 规范排序及错集合不能通过 | 0.012922 |
| test_drift_and_unavailable_preparation | 准备缺失和执行后漂移 | 0.020540 |
| test_failure_and_missing_report | 实际非零退出与缺报告 | 0.022273 |
| test_false_success_controls | 父 exit 0 下的 17 项伪通过反控 | 0.229198 |
| test_in_flight_and_interrupted | 并发重入、中断后无半份回执 | 0.011646 |
| test_inputs_and_selection_drift | 锁和选择快照不符拒绝 | 0.001635 |
| test_output_confinement | 越界和 reparse 替身拒绝 | 0.006792 |
| test_recompute_from_raw_report | 错签、错字段和重新计算摘要的损坏原件被拒 | 0.047916 |
| test_request_and_independent_approval | 指定身份必须与独立核准一致 | 0.009206 |
| test_retry_chain | 错前件和伪造上轮状态被拒，保留原 NOT_RUN | 0.037406 |
| test_round_trip_and_read_only_replay | 重复接件只核验，冲突不覆盖 | 0.020181 |

2026-12-19 · stage: work · T-04 待授权。独立检查者 `independent_check` 在 Windows 逐键核对采集结果并对真实报告做漏项、错键和子校验失败反控，[内部检查记录](../../reviews/plan-1396.md)列出范围和实测。Windows 登记已同步 Spark 的新路径。下游 D2/D3 只复用已核准同身份的这一组，D7 采用 §9 的分段口径。当前不移除两端材料，不重跑 `1396-r01`，授权后只回收现有回执及报告。

2026-12-19 18:04:51 +08 · stage: work · PLAN-1396 r1 · T-04、T-05 通过，AC-01～03 已核，next: T-06。用户明确批准向指定 DGX Spark 交两份文件，仅用于本次复核，归档后删除。重新核验两端冻结提交 `8c61504fa51a3833fa1b987676d85aa642ac2ebe`、依赖版本、原请求和新根。只把本轮 `result.json`、`fixed/results.json` 放入 Spark 登记根下新建私有目录 `1396-r01/`。两件哈希与上述 Windows 独立记录完全相同。使用 Spark 原件及 §6 的公共参数执行 `python3 -B scripts/m35_windows_regression.py verify-result`，另传 `--result` 与独立 `--result-sha256`，exit 0，0.181 s，PASS 180/180。独立逐项比对两端 source_state、invocations、排序后的 180 个选中键和终态键均一致，均为 ok。将独立回执摘要替换为 64 个零，exit 2，0.145 s。两端专树均干净，未重跑请求。授权阻塞已解除。

T-05 接入说明见 [SD-01](../../specs/auto-test-case/fixed-regression-baseline-and-ownership.md)。D2/D3 仅可对本版原组使用本入口，其他组和界面、发行验证仍由原负责人执行。D7 分列制备、发现、执行、交接与等待成本。重试必须核上轮身份、使用新请求 ID。回退可独立使用原组命令和 D0 人工交接。

2026-12-19 · stage: review · scope: final · PLAN-1396 r1 · T-06 / AC-01～04 PASS。独立复审者 Codex `final_1396` 复核 `8c61504fa51a3833fa1b987676d85aa642ac2ebe`，基面及两端依赖见工作记录，原件与各项反控见[正式复审](../../reviews/plan-1396.md)。SD-01 仅修改固定回归规范，无新增组件或目标。next: T-07，保留主线 D2 与已核 D6 的规范内容。

2026-12-19 · stage: merge · prepared / landed / canonical_verified · AC-05。以 master `78f457c305cffe84143668c4b1bdef1e426836c4` 为第一父、冻结提交 `8c61504fa51a3833fa1b987676d85aa642ac2ebe` 为第二父，在本案专树合并后本地主线快进至 `b37c75fa41cec019d37bca52fe73676c0473d75e`。保留原签收提交便于按完整 HEAD 复核。唯一冲突为 D2 和 D6 同时在固定回归规范末尾增加章节，主线原文和复审过的 D6 增量逐字保留。增量 SHA-256 `50e57a0deb1a51c54f9cedd508849d32b8763dfc5ff3e0f79f211cff359dc777`，合并规范 `2f4505c70f2eabe3b8952b08304c4ef590c33117aaf121268fb96b407dc7b5e8`。三个脚本与冻结版逐字一致。依赖、60 个输入文件、固定调用、配置及工具均未变，复用上述 Windows 13 项专测和原入口的一次 180 项实际运行。主线 D1 的 D2 列表变化未改回执判据。合入版静态选择与实测一致（0.261709 s），在新 HEAD 提交旧请求按预期 exit 2（0.149916 s）。见[交付报告](../../reports/plan-1396.md)。

2026-12-19 · stage: archived · 已交付。授权的两个文件及材料待归档后移除，最终清理回执另记。

2026-12-19 · stage: cleaned · T-07 / AC-05 PASS，7/7。归档提交 `62b687eeaa4cfe60ce4d3611a761f51009d2b6eb`。归档操作前另一会话的主线同步触发相同规范冲突，本案未接管该会话，待其撤回变基后核实 `b37c75fa41` 仍是主线祖先。归档时 26 处链接、锚点按 Git 内容核实（0.612161 s）。未提交的路线草稿保留其余改动，另只修正 1399 草稿指向本案的链接，未纳入他案草稿。

- **Spark**　按实查 `~/autostack` 新根核两个仓的 Git 登记、进程、文件和全深度链接。先核授权两件的长度与哈希，归档后删除两件并复查不存在。随后删除 `plan-artifacts/plan-1396`，合计 21 文件 572729 字节（含授权两件）。`scripts/check-junctions.sh` 与全深度检查均无链接，移除只读 `.wt/lang-1396/{auto-down,auto-lang}` 及空组，合计 19961 文件 2177078079 字节。二次远程核查无目标路径、链接或 Git 登记。
- **Windows**　核对进程、所有权、HEAD、依赖、已合入祖先和实际输出。对 `D:/autostack/plan-artifacts/plan-1396` 与 `D:/autostack/.wt/lang-1396/{auto-lang,auto-down}` 先后两次执行 `pwsh -NoProfile -File D:/autostack/wt-guard.ps1` 均 clean。移除专树（18599 文件 2003028174 字节及 1376 文件 27489539 字节）、已合入的 `plan-1396-dev` 分支、空组与材料根（19 文件 1584783 字节），守卫后操作共 2.984081 s。两端普通构建缓存随树删除，未使用外部安装、其他盘符或仓内证据目录，未留存本案验证件，无具名持有。
- **批次**　1396 不触发十号或独立里程碑。上次 `covered_commit=f9486f370d8944e70cfc6c3b94907d8dddef64d9` 之后的 1380 批次仍由 Windows 主检出另行单实例执行。主检出尚有无关的 `rust/src` 未跟踪源码，未触碰、未跑 `cargo t all`、未更新覆盖提交。

## 10. 待澄清事项

Windows 负责人决定本次允许的提交、组和窗口。无法独立确认时保持 BLOCKED，不自行放宽。若需无人值守常驻代理或额外网络权限，另行确认，不属于首版。
