---
plan_id: PLAN-1389
status: drafting
feature_name: M3.5 X0 · Spark、Windows 与 Aunix 三机部署通道和结果回收
author: [Codex]
created_at: 2026-12-18
updated_at: 2026-12-18
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case]
current_step: 0
total_steps: 7
---

# [PLAN-1389] M3.5 X0 · Spark、Windows 与 Aunix 三机部署通道和结果回收

## 0. 变更摘要

保留 VMware NAT。Windows 负责选择构建和来宾、发起交付与回收结果。默认 B 由 x86-64 Aunix 主动从 ARM64 Spark 拉取。备用 A 由 Windows 用 `scp -3` 中转同一批字节。两路共用对端身份、独立摘要、暂存校验、失败恢复与结果记录。另给 X2 从来宾向 Spark 反向交付已批准 SDK 材料的入口。

## 1. 目标

执行者在 Windows 指定一次已冻结的构建、一个明确的虚拟机和一个新轮次，即可在这台 Aunix 上取得已核对的候选目录，回收该次消费的状态和结果。须能证明谁向谁传送、哪一件被接收、哪台机器实际消费、失败后上次良品能否重开。用独立小样本先验收，X3、X4 再以真实产品复用。

范围止于隔离的候选部署与结果回收。保留 Windows 原制备、Aunix 现有网络和安装状态。不做镜像、全局安装、正式版本切换、任意远程命令执行器或新的常驻服务。不得替 X1 判 ABI、替 X2 证明库同源或替 X3/X4 签应用通过。

## 2. 架构方案

| 角色 | 输入与动作 | 可交给下一步的输出 |
|---|---|---|
| Spark 生产者 | 从本案批准输出目录封装指定版本，冻结清单和正文 | 不可变候选、独立可核的 SHA-256、版本与来源记录 |
| Windows 调度者 | 读取本案配置与受信预期，核对两端别名，选定来宾、方向和尝试号 | 只含约定字段的请求、实际路由和控制记录。B 不经 Windows 应用层传送正文 |
| Aunix 接收者 | 在当前来宾确认自身身份，B 主动取件，A 使用目标暂存区中的中转件 | 核验后的独立目录、目标机收据和失败阶段。不给来宾开放入站转发 |
| 独立消费者 | 使用本机已核实的验收入口读取该目录，按自己的合同验证 | 运行结果、退出状态或明确未执行，由 Windows 按请求回收 |

以 `build_id` 标识不可变内容，以 `target_id` 标识来宾，以 `run_id` 标识一次交付，以 `attempt_id` 区分重试。重试可以换通道、不能换内容或来宾。更换目标必须创建新的请求。

## 3. 技术栈

拟使用 Python 3.11+ 标准库、系统 OpenSSH 客户端和 PowerShell 7。复用目标机已有解释器和 SSH 接入方式。首轮验证实际路径、可执行性、版本与双方传输能力。没有工具或读写权限时记录缺口，不改系统网络、安全配置、账号或默认软件。具体 CLI、JSON 字段和文件布局是本案拟实现的接口。

## 4. 需求分析与背景调查

依据 [v0.6 总路线](../roadmap-v0.6.md#v06-m35)、[Design 83 §5.2](../design/83-spark-native-linux-and-arm64.md#transfer)、[X0 主排期](../design/strategy/v06-m35-delivery-roadmap.md#x0)、[三机指南](../guides/m35-spark-execution.md#transfer)、[规范总览](../specs/overview.md)和[ACE Linux 制备与验收](../specs/auto-test-case/ace-linux-suite.md)。基面 auto-lang `e361073e5a`、auto-ui `206f0ad2`，实际开工和验收另记采用提交。用户已选 B 主 A 备并批准立项。此版只做规划，接到实施分派后在 auto-lang 专树执行。

### 4.1 已核事实和仍需现场确认的事项

- 本机 VMware 虚拟机配置为 NAT。物理网络与 VMnet8 分属两个网段，曾有两台不同来宾的租约。历史租约、显示名和能连上 SSH 都不足以证明是本次目标。Windows 的 `scp.exe` 帮助列有 `-3`。尚未验证 Windows 到两端的本轮连通性、Aunix 到 Spark 的读取权限或反向写入能力。
- [语言套件](../../scripts/ace_linux_suite.py)的 `check_platform`、`admit_bundle`、`run_bundle` 使用 x86-64 平台、外部 revision 和清单摘要，产出 `result.json`。原交付外层使用 SCP。X0 保留其目录关系、原始文件和摘要，不修改套件或放宽准入。
- [UI 工具准备](../../../auto-ui/scripts/prepare_autoui_linux.py)的 `ensure_openssl_sysroot` 现有从 Windows 取件逻辑。[Wayland 验收](../../../auto-ui/scripts/aunix_wayland_suite.py)的 `admit_bundle` 消费独立清单摘要。[单包生产](../../../auto-ui/scripts/build_aunix_a2r_package.py)会同时产生包目录和外部发布记录。两份文件一起搬运时仍由原发布来源给出预期。
- 先核 `scripts/deploy/` 和本轮已有小工具，只复用契合本案的实现。不要把网站发布、旧固定地址、旧计划缓存、登录凭据或整个仓作为输入。

### 4.2 依赖和写入边界

[1379](archive/1379-m35-spark-host-baseline.md)交实际 Spark 身份与可用工具，未交时可先做 T-01～03 的本地工作。与 [X1](1386-m35-spark-cross-toolchain.md)、[X2](../../../auto-ui/docs/plans/264-m35-aunix-sdk-sysroot.md) 并行，先发格式样例。X0 只新增独立工具与专测。X2 负责 SDK 的来源和导入，X3、X4 持有单包、工具包及整批脚本。1377、1378 原路径继续可用，无需等待 X0。避免占用 1380、批量回归或图形专测时段。只访问已分派的三机账户、指定目标和登记材料目录。

## 5. 详细设计

### 5.1 先确定操作对象

拟新增 `scripts/aunix_transfer.py`，另按需要拆分同名模块。Windows 侧只调本机已采用的工具，远端辅助程序须来自同一已核修订，部署在各机独立的工具目录。可用现有受信检出或经既有通道单独同步并核验辅助程序哈希。禁止从候选包自动加载接收器、验证器或安装脚本。

- 本机 `profile.json` 只放在登记目录，列 `schema_version=1`、Spark 和各来宾的逻辑 ID、已建立的 SSH 别名、各自登记根、预期 OS/CPU、来宾独立身份和允许的方向。区分 Windows 使用的 Spark 别名和 Aunix 内使用的 Spark 别名，两者须对应同一生产者。配置不包含账号秘密或任意 shell 文本。
- 目标身份用已确认的 SSH 主机身份加本机独立标识核验，可选用经批准的实例标识摘要。另核系统代际与架构。克隆导致身份冲突时停止，由环境负责人提供可区分的依据。日志只记录逻辑 ID 和必要摘要。不得跳过主机校验、自动接受变更、转发个人凭据、扫描其他设备或尝试其他账号。
- `preflight` 默认仅验证选中的一个来宾。先检查配置、工具和本案目录，再确认 Windows 能分别到达两端。B 额外在来宾验证能读取指定 Spark 小样本，A 只核 Windows 两段与 `-3` 能力。明确列出实际发起者、对端、系统与工具结果。没有明确目标时拒绝，禁止取列表首项。
- 传给 SSH 的远端调用限制为固定辅助入口和已验证的操作名。请求体以结构化数据传入，不能将路径、用户输入或清单拼成命令。远程路径由明确的根和受限 ID 派生。限定每步等待和总截止，非交互失败保留子进程退出码及脱敏诊断。超时须确认两端结束状态。

**首版配置示例**　以下只示意字段和方向，使用前替换为本案实际登记值。各侧配置保留本机所需字段，别名由本机已核准的 SSH 配置解析。只读账号无上传权限时不填写上传入口。示例的 `vm-a`、`vm-b` 为测试名。

```json
{
  "schema_version": 1,
  "plan_id": "PLAN-1389",
  "spark": {
    "from_windows": "spark-build",
    "from_guest": "spark-read",
    "identity_ref": "registered-spark",
    "machine": "aarch64",
    "export_root": "/example/x0/export"
  },
  "targets": {
    "vm-a": {
      "from_windows": "aunix-a",
      "identity_ref": "registered-guest-a",
      "machine": "x86_64",
      "scope": "/example/x0/guest-a"
    },
    "vm-b": {
      "from_windows": "aunix-b",
      "identity_ref": "registered-guest-b",
      "machine": "x86_64",
      "scope": "/example/x0/guest-b"
    }
  }
}
```

`identity_ref` 须能解析到本机登记的独立预期，缺记录即拒绝。实际部署只登记获准的实例。反向另配置 `spark.inbox_root` 与获准的收件别名。Windows 中转时，写入别名可与来宾使用的别名不同，两者都应核为该 Spark。不得让命令行、包或返回值覆盖配置中已登记的根。

### 5.2 封装与独立预期

首版按以下职责拆分，避免把交付包、收据和可信预期放在同一份可替换的文件里。

| 对象 | 生产者和必要内容 | 消费检查 |
|---|---|---|
| `payload.tar` | 生产侧从明确文件集合打包，保持相对层级、普通文件内容和需要的执行位 | 流式计算大小与 SHA-256。禁止直接解包到活跃目录 |
| `transfer.json` | 生产侧写版本、仓/计划、构建号、修订、类型、目标、ABI、原清单摘要、归档长度/摘要和逐文件表 | 每项含规范相对路径、字节数、内容摘要与执行位。排序稳定，清单不含自身摘要 |
| `request.json` | Windows 按已采用构建记录独立固定清单摘要、构建号、修订、类型、方向、目标、轮次与原发布预期 | 和选定目标、运行参数、实际远端身份及收件逐项相符。尝试号与路径选择作为附加记录 |
| `receipt.json` | 接收者在包外记录上述身份、尝试号、实际路径、起止、传输量、校验、状态及失败阶段 | Windows 按请求回收并复核，未收到确认时状态未知 |
| `result.json` 或原消费报告 | 消费者产生，在独立结果目录保存退出、双流摘要、结果与产物引用 | 回收时绑定该请求和收据摘要。保留原报告字段和失败语义 |

`seal` 先检查输出树不包含自身、旧版本、日志和无关材料。对来源在封装中改变、清单重名或同一构建号绑定不同内容报错。先写未发布目录，完成后才对取件端可见。构建记录通过已核的生产者控制通道取得，Windows 冻结请求后发送给目标。不得从收到的正文或旁边的可变清单反推预期。若业务还有发布签名或包外凭据，保留其既有校验。

### 5.3 两种传输共用一套接收逻辑

1. 拟设 `deliver` 默认为 `--route pull`。Windows 先按请求核对当前生产者和目标，再向指定来宾发送小型控制请求。Aunix 的本机进程从 Spark 的只读取件区读取这两个固定文件。记录来宾侧的调用和字节数。Windows 不下载正文再上传。
2. `--route relay` 从 Windows 运行 `scp -3`，分别复制 `transfer.json` 和 `payload.tar` 到同一来宾的新暂存区。用参数数组，禁止 `-R`、递归复制任意目录、通配或临时落一份完整正文。源和目标使用各自已核的别名。逐件检查子进程结果。
3. 只在已确认的直连不可用或未配置时显式改用 A，附原尝试和原因。对照测试可指定 `comparison` 单独运行。连接身份未知、认证被拒、权限错误、版本冲突、内容不符或消费者失败时保留首错，不自动换路。B 已完成但确认丢失时先按 §5.4 查状态。
4. 不论路径，目标同一接收器先验身份、版本和独立清单摘要，再核正文总量与归档摘要。检查成员类型、数量、大小、相对路径和逐件摘要，拒绝绝对路径、上跳、重复、大小写冲突、软硬链接、设备与越界。只向新目录逐件写普通文件，限制解包总量。按清单恢复普通执行位，不继承特殊权限。拒绝未知版本、缺件、多件、错误目标与原清单错配。接收完成前零业务启动。
5. 识别格式和目标字段的必要一致性，例如 x86-64 ELF 与 ARM64 收件声明冲突。不要替下游认定 ABI 兼容。保留原相对路径、发布凭据、锁和验包入口。Aunix 允许在确认后交付只读候选，消费输出写到包外新目录。

### 5.4 提交、幂等和恢复

- 各机登记根下面按计划、来宾、轮次、尝试隔离。`incoming` 和 `accepted` 位于同一文件系统。使用独占创建或等价锁保护同一目标和版本。并发提交时只有一次命中，其他请求读取已核状态或明确冲突。禁止先删除旧目录。
- 完整校验后在暂存内写接收记录，按不可变版本目录原子改名，随后更新本案候选索引。收据与业务目录分开。同版重复请求重核摘要，返回已接收，不重新运行消费者。同一个请求绑定不同摘要时拒绝。对照 B、A 用不同 run_id 和独立收件区，核各自真实传输，防止第二路只读缓存。
- `status` 能区分尚未接收、部分到达、已提交但应答丢失、已收件未运行、业务通过或失败。模拟断线、超时、空间不足和提交后控制端丢答。先核远端版本及收据，确认未提交方可换新尝试重传。恢复只操作本案隔离索引。用旧版本实际重开证明可用，失败不能把新件标成良品。
- `collect` 只取本次收据、允许的结果文件和必要诊断。校验身份、文件表、大小和摘要。传输成功但业务未执行时明确显示未执行。请求完整验收时缺结果、非零退出、内部失败或回收不完整均不得报通过。只重试回收，不能因此重跑已完成业务。

**本案目录约定**　以 `<scope>/<target_id>/<run_id>` 为一轮，接收机的 `incoming/<attempt_id>` 为独占暂存。验完将含 `payload/` 与 `receipt.json` 的候选目录整体提交到该轮的 `accepted/<build_id>`。同轮的 `results/<build_id>` 只给本案消费者写结果。Windows 的 `collect` 按该约定收件，保留请求及原始回执。示例 `ACCEPTED` 指向 `payload/`，`RESULT_DIR` 指向相应结果目录。若业务要求结果目录与包同父，在 `payload/` 下保持原先包的相对布局，使用独立的验收副本，回收时把指定报告映射到结果区，不修改已接收的正本。

### 5.5 SDK 反向交付和下游

X2 或本案独立夹具在 Aunix 的授权目录生成只含来源记录和批准文件的候选。Windows 选择 `return-sdk`，显式核方向和 Spark 的独立收件权限。首选由 Aunix 向专用收件区发送，具备替代条件时可由 Windows 用 `scp -3` 从来宾向 Spark 中转。反向场景的网络连接仍由来宾或 Windows 发起。禁止从 Spark 主动访问 NAT 后的来宾。没有写入授权时停止并明确缺项。

接收机为 ARM64 Spark，SDK 描述的库仍面向 x86-64 Aunix。把运输方向、接收主机、目标 ABI 分开验证。Spark 先验运输内容，再交 X2 独立检查代际、dev/lib 来源、导入和链接。本案可用非敏感小样本完成真实双向传输，X2 的材料验收单列。向 [X3](../../../auto-ui/docs/plans/265-m35-spark-counter-cross-package.md) 和 [X4](../../../auto-ui/docs/plans/266-m35-spark-batch-cross-delivery.md) 交调用、目录、收据及失败恢复例子。设计与路线只在实际采用后回填已验范围和提交。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/ace-linux-suite.md` | 在原外层 SCP 交付说明补充可选三机通道、独立预期、结果回收与原验包边界 | 与 1377 协调同节写入，保留原制备、准入和执行要求 | AC-02、AC-03、AC-04 |

仅在已核与原语言包的兼容性后沉淀该项。若本案只交共享工具且未被语言套件采用，复审写明未改变该规范，实际用法留在执行指南。设计与排期状态另行维护。

## 6. 测试设计

**以下全部待执行。** 本案实现时先用本地测试控制错误分支，再用三台机器运行同一份小样本。网络模拟、仅检查命令参数或只看到文件名均不能代替实际收件。使用真实来宾执行 Linux 专项。Windows 仅做本机脚本单测、调度、制备、传输和结果核对，禁用 WSL 代跑。

### 6.1 用例和判定

| ID | 输入及入口 | 必须观察的现象和负控 | 验收 |
|---|---|---|---|
| V-01 | `preflight` 选择登记的来宾甲，另构造缺目标、重复身份、来宾乙与甲错配 | 实际目标、CPU、角色和来源可核。错配在传正文前拒绝，乙零写入。第二台未获准时只在隔离配置替身做负控并注明 | AC-01 |
| V-02 | `seal` 冻结 v1 与 v2，查路径、归档与独立预期 | 含空格、中文文件名、嵌套目录、空文件、二进制与执行位均正确。正文和清单同改不能通过原预期 | AC-01 |
| V-03 | 三机真实 B，默认 `deliver` | Aunix 本机发起读取，完整接收 v1，Windows 只调度并核回执。真实消费者读取原样本，业务值为 42 | AC-02 |
| V-04 | 同一个 v1 另开轮次强制 A 对照 | Windows 的两个 `scp -3` 子调用确实传输，目标文件表、权限和原摘要与 B 相同，业务仍为 42。不得命中 B 的版本目录后直接宣称成功 | AC-02 |
| V-05 | 模拟 B 直连不可用，再明确选 A。另测主机身份异常、授权被拒和内容不符 | 可换路的首败与新尝试均留存，版本及来宾不变。后面三类停止，A 自动调用数为零 | AC-02 |
| V-06 | 分别构造截断、额外成员、路径越界、重名、链接、错架构和错误发布摘要 | 两路共用接收器具名拒绝，旧良品内容不变。实际三机至少传一次受控坏副本，验拒绝阶段与零启动 | AC-03 |
| V-07 | v1 已用，v2 在传输或提交前失败，再正确重传 | 旧版实际重开仍为 42。正确 v2 读得 43，重选 v1 仍为 42。仅改临时索引，其他来宾与系统安装不变 | AC-03 |
| V-08 | 提交成功后丢答、同请求重试、并发接收与同号异物 | `status` 找回原版本，只有一次提交。重复收件不重复运行。内容冲突拒绝。超时和失败残留有明确归属 | AC-03 |
| V-09 | `return-sdk` 从 Aunix 反向交付一份批准的小样本 | Spark 实际收件，来源及内容相同，目标 ABI 仍指 x86-64。读权限不能当写权限，错方向或错误目标拒绝 | AC-04 |
| V-10 | 回收成功、失败、未运行、错轮次及回收中断 | 目标实测输出与 Windows 报告一致。测试非零或内部失败不能因 SCP 成功而变绿。缺结果保留待验，重复回收不重启消费者 | AC-04 |

**基准样本**　拟加 `scripts/tests/aunix_transfer_fixture.py`，从本案已核源码独立运行。为 v1 写 `value.txt` 的 UTF-8 字节 `42` 加 LF，v2 只改为 `43` 加 LF。包含 §6.1 的其他类型，另保存预先计算的逐件预期。测试消费者从目标接收目录读实际值，用独立参数给预期，输出 `value=42` 或 `value=43`，记录运行计数、退出与双流。用 v1 对错预期 43 必须失败。运行器位于已验工具目录，包内仅有数据。若 X1 已交付可追加真实 ELF，保留其独立目标验证，不等待后续产品开工。

### 6.2 实施后的预期命令

按[执行指南 §1](../guides/m35-spark-execution.md)登记三端根和每轮身份，按[§6](../guides/m35-spark-execution.md#transfer)核权限与别名。下列入口均为拟增。T-02 交封装、预期与离线测试，T-03 交收件和状态，T-04 交两条通道，T-05 交反向与回收。实现若调整参数，同步本节与指南后再交下一案。

**第一步，专树根做离线专测。** Windows 用 PowerShell 7，Spark 和 Aunix 以原生 Python 复验适用的文件权限和路径行为。要求列出实际发现数和失败测试名，零发现不能通过。

```powershell
python -B -m unittest discover -s scripts/tests -p "test_aunix_transfer.py" -v
if ($LASTEXITCODE -ne 0) { throw "transfer unit tests failed" }
python -B scripts/aunix_transfer.py --help
if ($LASTEXITCODE -ne 0) { throw "missing X0 CLI" }
```

**第二步，Spark 生产样本。** 在 Spark 的本案专树按指南定义 `P`、`run_m35`。先确认 `P` 是已登记且不与其他计划复用的目录，候选只在对应的受控取件根中提供。

```bash
run_m35 fixture python3 -B scripts/tests/aunix_transfer_fixture.py make \
  --version v1 --out "$P/input-v1"
run_m35 seal python3 -B scripts/aunix_transfer.py seal \
  --source "$P/input-v1" --kind fixture --build-id x0-v1 \
  --revision "$(git rev-parse HEAD)" --out "$P/export/x0-v1"
run_m35 digest sha256sum "$P/export/x0-v1/transfer.json"
```

在同一修订用新目录制备 v2。Windows 通过已核控制通道独立确认构建记录。拟由 `request` 子命令把已核摘要、构建号、预期修订、类型、来宾和轮次写入不可覆盖的请求文件。样例用两个 run_id 和同一 build_id。实际文件路径在本次登记根内，变量由执行者按 §5.1 核实后给出。`$X0Scope` 为新一轮本机材料根，`$ProfileFile` 位于本机登记区，`$VmId` 为选中的逻辑 ID，`$ExpectedSha`、`$SourceRevision` 来自独立生产记录。

**第三步，Windows 调度两个真实试验。** 先跑 B，保留收据并完成消费。A 另起轮次。以下 PowerShell 函数只在当前会话使用。发生意外非零立即停当前试验，保留现场后再按原因决定是否重试。

```powershell
function Invoke-M35TransferCheck {
    param([string[]]$Arguments)
    python -B scripts/aunix_transfer.py @Arguments
    if ($LASTEXITCODE -ne 0) { throw "X0 operation failed ($LASTEXITCODE)" }
}
$common = @("--profile", $ProfileFile, "--target", $VmId)
$producer = @("--build-id", "x0-v1", "--kind", "fixture", "--revision", $SourceRevision,
              "--manifest-sha256", $ExpectedSha)
$pull = Join-Path $X0Scope "pull.json"
$relay = Join-Path $X0Scope "relay.json"
Invoke-M35TransferCheck -Arguments (@("preflight") + $common + @("--route", "pull"))
Invoke-M35TransferCheck -Arguments (@("request") + $common + $producer + @("--run-id", "b01", "--out", $pull))
Invoke-M35TransferCheck -Arguments (@("deliver") + $common + @("--request", $pull, "--attempt-id", "b01a"))
Invoke-M35TransferCheck -Arguments (@("status") + $common + @("--request", $pull))
```

只在指定 Aunix 上运行下段。`X0_TOOLS` 为已核工具根，`ACCEPTED` 为从本次收据核实的业务目录，`RESULT_DIR` 为此次包外新目录。测试夹具从相邻接收记录绑定 run_id 和收据摘要，不能从正文推导预期。

```bash
python3 -B "$X0_TOOLS/scripts/tests/aunix_transfer_fixture.py" consume \
  --input "$ACCEPTED" --expect 42 --out "$RESULT_DIR"
```

继续在原 PowerShell 会话回收 B，再对照 A。完成 A 后用同样方法消费并回收 `$relay` 的独立结果，核实实际传输计数。未收齐时用 `status` 查询，不得靠重建来补回执。

```powershell
Invoke-M35TransferCheck -Arguments (@("collect") + $common + @("--request", $pull, "--require-result"))
Invoke-M35TransferCheck -Arguments (@("preflight") + $common + @("--route", "relay"))
Invoke-M35TransferCheck -Arguments (@("request") + $common + $producer + @("--run-id", "a01", "--out", $relay))
Invoke-M35TransferCheck -Arguments (@("deliver") + $common + @("--request", $relay, "--attempt-id", "a01a",
    "--route", "relay", "--reason", "comparison"))
Invoke-M35TransferCheck -Arguments (@("status") + $common + @("--request", $relay))
```

**第四步，恢复、反向和失败回收。** 用测试替身精确模拟 V-05～08，不修改防火墙、VMware、全局路径或他人进程。真实目标用独立副本验证截断、v1→失败→v1→v2 和失败回收。故意非零时检查预期阶段、实际退出和未提交证明。反向先在 Aunix 以 `seal --kind sdk-fixture` 封装本案非敏感材料。按同样的 `request` 入口显式传 `--direction aunix-to-spark` 生成 `$SdkRequest`。核准写入后使用下列预期命令。直送为默认，另验反向中转时按独立轮次传 `--route relay --reason comparison`，不得自动尝试未授权目录。

```powershell
Invoke-M35TransferCheck -Arguments (@("return-sdk") + $common + @("--request", $SdkRequest, "--attempt-id", "s01a"))
Invoke-M35TransferCheck -Arguments (@("status") + $common + @("--request", $SdkRequest))
```

**证据和测试范围**　记录每轮阶段、双方实际字节、传输时间、目标校验时间、消费时间和结果回收时间。分别列首败和重试。只改独立 Python 工具时做上述专测与真实三机验证。若触及其他入口，先按责任分工协调，追加对应完整固定组。仅选组、编译成功和模拟网络均不得代签 Linux 或产品实跑。无需为本案默认发起完整 ACE、图形或全仓回归。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、V-02 证明目标、请求、来源、独立预期和实际字节一一对应。错误来宾、输入与路径被拒绝。 |
| AC-02 | work | V-03～V-05 真实 B 与真实 A 各完成一次独立交付，收到同版相同内容，首选和切换边界可复核。仅 A 可用时 B 继续待验。 |
| AC-03 | work | V-06～V-08 接收前拒绝、旧版重开、正确重试、幂等与丢答恢复均成立，未改其他来宾、安装或网络。 |
| AC-04 | work | V-09、V-10 实际反向交付成功，结果回收准确区分通过、失败和未运行。样本与真实 SDK、业务结果分别标注。 |
| AC-05 | review | 独立追查两个实际发起端、一次错目标、一次提交后丢答和一次失败回收。复算独立预期与旧版结果，检查日志无敏感内容、无隐式回退。 |
| AC-06 | merge | 在冻结提交核适用验证并集、正式采用脚本身份和可复建交接。X1～X4 有明确入口与限制，1377、1378 原路保持可用。登记三个位置的材料与清理去向。 |

## 8. 执行步骤

预定 `plan-1389-dev`，一案一树，按仓内布局 `D:/autostack/.wt/lang-1389/auto-lang` 或已关联的本案专树。主检出维护计划。先登记 `D:/autostack/plan-artifacts/plan-1389/` 及两端实际专用目录、用途、负责人和在途状态。只在专树写代码。远端实施副本必须能对应采用的同一修订。若有任务系统，沿用下列 ID。

- [ ] T-01 · work · 可立即开始。核 §4 的现有脚本、1379 身份与三机目录。形成目标映射、请求和结果样例，先交 X1～X4。核 V-01 和 AC-01 的前置，缺端点时继续离线工作。
- [ ] T-02 · work · 接 T-01。新增 `scripts/aunix_transfer.py`、`scripts/tests/test_aunix_transfer.py` 和 `scripts/tests/aunix_transfer_fixture.py`。实现配置核对、preflight、seal、request 和基准样本，跑 V-01、V-02，核 AC-01。
- [ ] T-03 · work · 接 T-02。在同一工具实现共用接收、独立校验、收据、status 和版本恢复。用隔离替身核 V-06、V-07、V-08，交 AC-03 的离线结果及实际需要补验的分支。
- [ ] T-04 · work · 接 T-03 和三机授权环境。接入 B、A 和显式切换，分别交付 v1，复验坏副本与 v2 恢复。核 V-03、V-04、V-05、V-06、V-07、V-08 和 AC-02、AC-03。先交已验路径，缺任何一路不得整案结清。
- [ ] T-05 · work · 接 T-04，反向与回收单测可在 T-03 后先写。实现 return-sdk、collect，完成 V-09、V-10 和 AC-04。核首次失败、实际阶段用时和 X2/X3/X4 接收步骤，回填本案 §9。
- [ ] T-06 · review · 接 T-01～T-05。独立按 AC-01～AC-05 复查真实端点与调用、异常结果、回退边界、遗漏项和 SD-01。失败退回对应任务，写复审提交、未覆盖范围与规范影响。
- [ ] T-07 · merge · 接 T-06。按 AC-06 在冻结版本核实际并集和跨案交接，按采用事实更新指南、设计状态和路线。核三机登记与收尾、折叠摘要、归档链接、工作树守卫和批量台账。保留尚被其他案依赖的具名材料须注明负责人、理由和释放条件。

## 9. 复审记录

2026-12-18 · stage: new · PLAN-1389 r1 · outcome: pass · next: work（T-01 先核已有工具、机器身份和登记目录，离线部分可并行）。规划依据为上述两仓基面、用户确认的 B 主 A 备、Design 83 r3 §5.2 与 M3.5 r3 X0。此处仅登记立项，未实施、未连接目标、未运行产品或三机测试。

后续每轮追加任务、V/AC、采用提交、机器与逻辑目标、构建号、轮次、尝试号、方向、方式、独立摘要、命令、返回、阶段时间、旧版重开、回收、未验项和下一步。避免写入凭据、完整账户配置或未经脱敏的日志。

## 10. 待澄清事项

- Spark 与虚拟机环境负责人确认可用别名、实例身份、登记目录、直连读取和反向收件权限。缺项时先做离线测试与已授权方向，按待验项逐项关闭。只在无法区分目标或确实缺授权时交负责人处理。
- X2 负责人提供可合法交付的真实 SDK 来源及预期，X3、X4 负责人提供可独立验证的发布依据和消费报告。X0 先以受控小样本验证通道，真实库与产品的验收保留在对应计划。
