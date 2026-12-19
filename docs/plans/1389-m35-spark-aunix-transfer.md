---
plan_id: PLAN-1389
status: executing
feature_name: M3.5 X0 · Spark、Windows 与 Aunix 三机部署通道和结果回收
author: [Codex]
created_at: 2026-12-18
updated_at: 2026-12-19
plan_revision: 2
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case]
current_step: 5
total_steps: 8
---

# [PLAN-1389] M3.5 X0 · Spark、Windows 与 Aunix 三机部署通道和结果回收

## 0. 变更摘要

**r2 · 2026-12-19**　用户批准 C 用于日常开发。基础环境已建，Spark 可用 `ssh aunix` 自主上传、执行和取回报告，见[现用指南](../guides/m35-spark-execution.md#dev-tunnel)与 §9。统一工具的开发和验收仍待执行。T-01～07 保留原编号，新增 T-08，接 T-03 后可与 T-04 并行。首选复用现有服务，不再生成密钥或重建同一监听。

**work · 2026-12-19 · a4a968ada8**　统一工具、fixture 与 44 项离线专测已落地，三文件均经 Windows、Spark、Aunix 复验；独立复审后的结果分类/传输指纹/路径边界修复已并入最终硬化提交。正式 A 中转、C 全链、v1/v2 恢复、受控坏副本、SDK 反向 relay 和结果回收均已在真实三机重跑，证据与剩余阻塞见 §9。B 拉取与 Aunix 直送 Spark 仍缺独立授权，T-04、T-06、T-07 未闭合；本案继续 `executing`。

正式交付保留 VMware NAT。Windows 负责选择构建和来宾、发起交付与回收结果。默认 B 由 x86-64 Aunix 主动从 ARM64 Spark 拉取。备用 A 由 Windows 用 `scp -3` 中转同一批字节。两路共用对端身份、独立摘要、暂存校验、失败恢复与结果记录。另给 X2 从来宾向 Spark 反向交付已批准 SDK 材料的入口。

## 1. 目标

开发时 Spark 面向获准的 Aunix 独立执行开发轮次，无需 Windows Agent 逐轮调度。正式交付时，执行者在 Windows 指定一次已冻结的构建、一个明确的虚拟机和一个新轮次，即可在这台 Aunix 上取得已核对的候选目录，回收该次消费的状态和结果。须能证明谁向谁传送、哪一件被接收、哪台机器实际消费、失败后上次良品能否重开。用独立小样本先验收，X3、X4 再以真实产品复用。

范围止于隔离的候选部署与结果回收。保留 Windows 原制备、Aunix 现有网络和安装状态。不做镜像、全局安装、正式版本切换、任意远程命令执行器或额外业务守护进程。复用已单独批准的 Aunix 用户级隧道。不得替 X1 判 ABI、替 X2 证明库同源或替 X3/X4 签应用通过。

**调用边界说明（不改变 r2 验收与在途进度）**　Spark 通过 SSH 向 Aunix 交件、执行命令行和无头检查、回收结果。传输成功、进程退出和应用画面分项记录。真实 Wayland 操作与恢复由 Windows 侧 [W3b · OS-102](../design/strategy/v06-m35-delivery-roadmap.md#w3b) 在来宾控制台完成。X0 无需等图形窗口，也不能用图形通过抵扣 B/A 路由验证。

## 2. 架构方案

| 角色 | 输入与动作 | 可交给下一步的输出 |
|---|---|---|
| Spark 生产者与 C 调用方 | 冻结候选。C 以本机构建记录固定独立预期，在 Spark 发起发送并回收目标结果 | 不可变候选、SHA-256、开发请求与运行报告。不得自行批准正式发布 |
| Windows 正式调度者 | 读取本案配置与受信预期，核对两端别名，选定来宾、方向和尝试号 | 只含约定字段的请求、实际路由和控制记录。B 不经 Windows 应用层传送正文 |
| Aunix 接收者 | 在当前来宾确认自身身份，B 主动取件，A 使用中转件，C 主动维持隧道并接受验证候选 | 核验后的独立目录、目标机收据和失败阶段。不向局域网暴露来宾 SSH |
| 独立消费者 | 使用本机已核实的验收入口读取该目录，按自己的合同验证 | 运行结果、退出状态或明确未执行，由该轮 Spark 或 Windows 调用方按请求回收 |

以 `build_id` 标识不可变内容，以 `target_id` 标识来宾，以 `run_id` 标识一次交付，以 `attempt_id` 区分重试。正式 B/A 仅按 §5.3 显式换路，不换内容或来宾。C 的开发请求与正式交付分开建轮，不可跨用途重试。更换目标必须创建新的请求。

## 3. 技术栈

拟使用 Python 3.11+ 标准库、系统 OpenSSH 客户端和 PowerShell 7。开发侧已有 SSH、rsync 和 SCP。复用目标机已有解释器和 SSH 接入方式。首轮验证实际路径、可执行性、版本与双方传输能力。没有工具或读写权限时记录缺口，不改系统网络、安全配置、账号或默认软件。具体 CLI、JSON 字段和文件布局是本案拟实现的接口。

## 4. 需求分析与背景调查

依据 [v0.6 总路线](../roadmap-v0.6.md#v06-m35)、[Design 83 §5.2](../design/83-spark-native-linux-and-arm64.md#transfer)、[X0 主排期](../design/strategy/v06-m35-delivery-roadmap.md#x0)、[三机指南](../guides/m35-spark-execution.md#transfer)、[规范总览](../specs/overview.md)和[ACE Linux 制备与验收](../specs/auto-test-case/ace-linux-suite.md)。基面 auto-lang `e361073e5a`、auto-ui `206f0ad2`，实际开工和验收另记采用提交。用户已选 B 主 A 备并批准立项。此版只做规划，接到实施分派后在 auto-lang 专树执行。

### 4.1 已核事实和仍需现场确认的事项

- 本机 VMware 虚拟机配置为 NAT。物理网络与 VMnet8 分属两个网段，曾有两台不同来宾的租约。历史租约、显示名和能连上 SSH 都不足以证明是本次目标。Windows 的 `scp.exe` 帮助列有 `-3`。Windows 至两端及 C 已连通。B 读取权限、A 双端中转与反向 SDK 写入仍需分别验证。
- [语言套件](../../scripts/ace_linux_suite.py)的 `check_platform`、`admit_bundle`、`run_bundle` 使用 x86-64 平台、外部 revision 和清单摘要，产出 `result.json`。原交付外层使用 SCP。X0 保留其目录关系、原始文件和摘要，不修改套件或放宽准入。
- [UI 工具准备](../../../auto-ui/scripts/prepare_autoui_linux.py)的 `ensure_openssl_sysroot` 现有从 Windows 取件逻辑。[Wayland 验收](../../../auto-ui/scripts/aunix_wayland_suite.py)的 `admit_bundle` 消费独立清单摘要。[单包生产](../../../auto-ui/scripts/build_aunix_a2r_package.py)会同时产生包目录和外部发布记录。两份文件一起搬运时仍由原发布来源给出预期。
- 先核 `scripts/deploy/` 和本轮已有小工具，只复用契合本案的实现。不要把网站发布、旧固定地址、旧计划缓存、登录凭据或整个仓作为输入。

- C 的实测基线见 §9。Spark 上的两次独立 SSH 连接分别验证隧道对端与开发目标。固定身份、密钥和服务由环境负责人维护。工具只读使用已登记的别名，禁止将机器地址、私钥、授权文件或用户配置复制进仓库。
- 本次已有 Rust x86-64 GNU 目标和宿主 Zig。1386 继续核自己的指纹、版本、实际混合探针与反控。UI-264 通过 C 可确认开发目标的系统代际和库路径，SDK 材料来源、交付权限、加载与产品验证仍归各案。

### 4.2 依赖和写入边界

[1379](archive/1379-m35-spark-host-baseline.md)已归档并交出实际 Spark 身份与可用工具。T-01 复核当前身份，可先做 T-01～03 的本地工作。与 [X1](archive/1386-m35-spark-cross-toolchain.md)、[X2](../../../auto-ui/docs/plans/archive/264-m35-aunix-sdk-sysroot.md) 并行，先发格式样例。X0 只新增独立工具与专测。X2 负责 SDK 的来源和导入，X3、X4 持有单包、工具包及整批脚本。1377、1378 原路径继续可用，无需等待 X0。避免占用 1380、批量回归或图形专测时段。只访问已分派的三机账户、指定目标和登记材料目录。

## 5. 详细设计

### 5.1 先确定操作对象

拟新增 `scripts/aunix_transfer.py`，另按需要拆分同名模块。Windows 和 Spark 分别只调本机已采用的工具，远端辅助程序须来自同一已核修订，部署在各机独立的工具目录。可用现有受信检出或经既有通道单独同步并核验辅助程序哈希。禁止从候选包自动加载接收器、验证器或安装脚本。

- 本机 `profile.json` 只放在登记目录，列 `schema_version=1`、Spark 和各来宾的逻辑 ID、已建立的 SSH 别名、各自登记根、预期 OS/CPU、来宾独立身份和允许的方向。区分 Windows 使用的 Spark 别名和 Aunix 内使用的 Spark 别名，两者须对应同一生产者。配置不包含账号秘密或任意 shell 文本。
- 目标身份用已确认的 SSH 主机身份加本机独立标识核验，可选用经批准的实例标识摘要。另核系统代际与架构。克隆导致身份冲突时停止，由环境负责人提供可区分的依据。日志只记录逻辑 ID 和必要摘要。不得跳过主机校验、自动接受变更、转发个人凭据、扫描其他设备或尝试其他账号。
- `preflight` 默认仅验证选中的一个来宾。先检查配置、工具和本案目录，正式 B/A 再确认 Windows 能分别到达两端。C 在 Spark 只验证所选端点及实际来宾，见 §5.6。B 额外在来宾验证能读取指定 Spark 小样本，A 只核 Windows 两段与 `-3` 能力。明确列出实际发起者、对端、系统与工具结果。没有明确目标时拒绝，禁止取列表首项。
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
| `request.json` | 正式由 Windows、开发由 Spark 按已采用构建记录独立固定清单摘要、构建号、修订、类型、方向、目标、轮次与原发布预期 | 和选定目标、运行参数、实际远端身份及收件逐项相符。尝试号与路径选择作为附加记录 |
| `receipt.json` | 接收者在包外记录上述身份、尝试号、实际路径、起止、传输量、校验、状态及失败阶段 | 发起方按请求回收并复核，未收到确认时状态未知 |
| `result.json` 或原消费报告 | 消费者产生，在独立结果目录保存退出、双流摘要、结果与产物引用 | 回收时绑定该请求和收据摘要。保留原报告字段和失败语义 |

`seal` 先检查输出树不包含自身、旧版本、日志和无关材料。对来源在封装中改变、清单重名或同一构建号绑定不同内容报错。先写未发布目录，完成后才对取件端可见。构建记录通过已核的生产者控制通道取得，发起方按用途冻结请求后发送给目标。不得从收到的正文或旁边的可变清单反推预期。若业务还有发布签名或包外凭据，保留其既有校验。

### 5.3 正式双路传输与三路共用的接收逻辑

1. 正式交付拟设 `deliver` 默认为 `--route pull`。Windows 先按请求核对当前生产者和目标，再向指定来宾发送小型控制请求。Aunix 的本机进程从 Spark 的只读取件区读取这两个固定文件。记录来宾侧的调用和字节数。Windows 不下载正文再上传。
2. `--route relay` 从 Windows 运行 `scp -3`，分别复制 `transfer.json` 和 `payload.tar` 到同一来宾的新暂存区。用参数数组，禁止 `-R`、递归复制任意目录、通配或临时落一份完整正文。源和目标使用各自已核的别名。逐件检查子进程结果。
3. 只在已确认的直连不可用或未配置时显式改用 A，附原尝试和原因。对照测试可指定 `comparison` 单独运行。连接身份未知、认证被拒、权限错误、版本冲突、内容不符或消费者失败时保留首错，不自动换路。B 已完成但确认丢失时先按 §5.4 查状态。
4. 不论路径，目标同一接收器先验身份、版本和独立清单摘要，再核正文总量与归档摘要。检查成员类型、数量、大小、相对路径和逐件摘要，拒绝绝对路径、上跳、重复、大小写冲突、软硬链接、设备与越界。只向新目录逐件写普通文件，限制解包总量。按清单恢复普通执行位，不继承特殊权限。拒绝未知版本、缺件、多件、错误目标与原清单错配。接收完成前零业务启动。
5. 识别格式和目标字段的必要一致性，例如 x86-64 ELF 与 ARM64 收件声明冲突。不要替下游认定 ABI 兼容。保留原相对路径、发布凭据、锁和验包入口。Aunix 允许在确认后交付只读候选，消费输出写到包外新目录。

### 5.4 提交、幂等和恢复

- 各机登记根下面按计划、来宾、轮次、尝试隔离。`incoming` 和 `accepted` 位于同一文件系统。使用独占创建或等价锁保护同一目标和版本。并发提交时只有一次命中，其他请求读取已核状态或明确冲突。禁止先删除旧目录。
- 完整校验后在暂存内写接收记录，按不可变版本目录原子改名，随后更新本案候选索引。收据与业务目录分开。同版重复请求重核摘要，返回已接收，不重新运行消费者。同一个请求绑定不同摘要时拒绝。对照 B、A 用不同 run_id 和独立收件区，核各自真实传输，防止第二路只读缓存。
- `status` 能区分尚未接收、部分到达、已提交但应答丢失、已收件未运行、业务通过或失败。模拟断线、超时、空间不足和提交后控制端丢答。先核远端版本及收据，确认未提交方可换新尝试重传。恢复只操作本案隔离索引。用旧版本实际重开证明可用，失败不能把新件标成良品。
- `collect` 只取本次收据、允许的结果文件和必要诊断。校验身份、文件表、大小和摘要。传输成功但业务未执行时明确显示未执行。请求完整验收时缺结果、非零退出、内部失败或回收不完整均不得报通过。只重试回收，不能因此重跑已完成业务。

**本案目录约定**　以 `<scope>/<target_id>/<run_id>` 为一轮，接收机的 `incoming/<attempt_id>` 为独占暂存。验完将含 `payload/` 与 `receipt.json` 的候选目录整体提交到该轮的 `accepted/<build_id>`。同轮的 `results/<build_id>` 只给本案消费者写结果。Windows 或 Spark 的 `collect` 按该约定收件，保留请求及原始回执。示例 `ACCEPTED` 指向 `payload/`，`RESULT_DIR` 指向相应结果目录。若业务要求结果目录与包同父，在 `payload/` 下保持原先包的相对布局，使用独立的验收副本，回收时把指定报告映射到结果区，不修改已接收的正本。

### 5.5 SDK 反向交付和下游

X2 或本案独立夹具在 Aunix 的授权目录生成只含来源记录和批准文件的候选。Windows 选择 `return-sdk`，显式核方向和 Spark 的独立收件权限。首选由 Aunix 向专用收件区发送，具备替代条件时可由 Windows 用 `scp -3` 从来宾向 Spark 中转。正式 SDK 反向交付仍由来宾或 Windows 发起。C 只允许经登记的回环端点做开发操作与按轮回收，不能据此扩大 SDK 授权。没有写入授权时停止并明确缺项。

接收机为 ARM64 Spark，SDK 描述的库仍面向 x86-64 Aunix。把运输方向、接收主机、目标 ABI 分开验证。Spark 先验运输内容，再交 X2 独立检查代际、dev/lib 来源、导入和链接。本案可用非敏感小样本完成真实双向传输，X2 的材料验收单列。向 [X3](../../../auto-ui/docs/plans/archive/265-m35-spark-counter-cross-package.md) 和 [X4](../../../auto-ui/docs/plans/archive/266-m35-spark-batch-cross-delivery.md) 交调用、目录、收据及失败恢复例子。设计与路线只在实际采用后回填已验范围和提交。

### 5.6 C · 接入已验证的开发端点（T-08）

**已可直接使用**　读[指南 §6 开发通道](../guides/m35-spark-execution.md#dev-tunnel)。在有授权的 Spark 用户上下文，`ssh -nT aunix 'uname -m'` 应返回 `x86_64`。端口已就绪时不重复开隧道。检查来宾逻辑 ID、实际系统代际、主机身份和目录。用户 SSH 权限不构成工具可执行任意命令的授权。

**拟增 CLI**　保持 Windows 正式 B/A 原有接口和默认值。Spark 侧的 `preflight`、`request`、`deliver`、`status` 和 `collect` 显式传 `--route dev-tunnel`，绑定开发用途与 `spark-to-aunix`。采用独立的本地开发配置，映射一个 `target_id` 到一个已登记的 SSH 别名、来宾身份、架构与允许的材料根。拒绝请求中的原始主机、端口、凭据、命令文本和未登记路径。开发请求不得用于正式安装、发行验收或 `return-sdk`。

1. 在 Spark 核宿主 ARM64、监听仅在已批准的回环端点、实际 SSH 主机校验和目标 x86-64。将工具所需的目标侧解释器解析为经验证的明确路径，不能假设非交互 PATH 含 python3。来宾当前系统代际、包目标、源码、独立预期和工具版本任一不符则停止。
2. 复用 §5.2 的封装与独立构建记录。通过参数数组调用已有 `rsync` 或 `scp`，只发送已选的 `transfer.json` 与 `payload.tar` 到本轮新建暂存区。归档、清单及独立预期分别校验。调用 §5.3～5.4 同一接收器核逐文件表、原子提交和保旧。禁止写活跃安装目录。传输端退出 0 只记录传输结果。
3. 复用已核部署的目标辅助入口，固定允许的验证操作及结构化请求。本案验证只运行受控样本，X1～X4 由各自负责人验证真实消费者。程序的退出码、stdout、stderr、超时、内部断言和报告必须可区别。回收到 Spark 的本轮包外目录，绑定候选哈希、请求和收据，保留首次失败。
4. 断线后先查 `status`。未提交才能开新尝试，已提交缺报告只做 `collect`，未能确认执行结果时保留未知。不得自动重跑业务、跳转到其他来宾或改走正式通道。开发别名与服务属于长期基础设施，归档清理时只移除本案材料。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/ace-linux-suite.md` | 在原外层 SCP 交付说明补充可选三机通道、独立预期、结果回收与原验包边界 | 与 1377 协调同节写入，保留原制备、准入和执行要求 | AC-02、AC-03、AC-04 |

仅在已核与原语言包的兼容性后沉淀该项。若本案只交共享工具且未被语言套件采用，复审写明未改变该规范，实际用法留在执行指南。设计与排期状态另行维护。

## 6. 测试设计

**统一工具的 V-01～13 待执行。** §9 的 C 环境证据可按身份复用，但没有覆盖待开发 CLI 和状态机。 本案实现时先用本地测试控制错误分支，再用三台机器运行同一份小样本。网络模拟、仅检查命令参数或只看到文件名均不能代替实际收件。使用真实来宾执行 Linux 专项。Windows 仅做本机脚本单测、调度、制备、传输和结果核对，禁用 WSL 代跑。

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
| V-11 | C preflight，正确目标及错主机、非回环或错误架构对照 | 正确端点报告逻辑身份。错误副本在上传前拒绝，无切换、无写入，不改变真实主机配置 | AC-07 |
| V-12 | Spark 发起真实传输、校验、执行及回收 | 正件结果 42。错误摘要在提交前拒绝，业务非零和故意失败断言分别回收。重复请求不得重复执行 | AC-07 |
| V-13 | C 断线、丢答和恢复 | 断线模拟覆盖提交前后。核服务重连及目标身份、旧版可重开、按状态重试。真实中断只在授权空闲窗口验证，可复用 §9 的同服务证据 | AC-07 |

**基准样本**　拟加 `scripts/tests/aunix_transfer_fixture.py`，从本案已核源码独立运行。为 v1 写 `value.txt` 的 UTF-8 字节 `42` 加 LF，v2 只改为 `43` 加 LF。包含 §6.1 的其他类型，另保存预先计算的逐件预期。测试消费者从目标接收目录读实际值，用独立参数给预期，输出 `value=42` 或 `value=43`，记录运行计数、退出与双流。用 v1 对错预期 43 必须失败。运行器位于已验工具目录，包内仅有数据。若 X1 已交付可追加真实 ELF，保留其独立目标验证，不等待后续产品开工。

### 6.2 实施后的预期命令

按[执行指南 §1](../guides/m35-spark-execution.md)登记三端根和每轮身份，按[§6](../guides/m35-spark-execution.md#transfer)核权限与别名。下列入口已在 `plan-1389-dev` 的 `a4a968ada8` 实现，完整参数见执行指南 §6.0；实际结果见 §9。T-02 交封装、预期与离线测试，T-03 交收件和状态，T-04 交正式双路，T-05 交反向与回收，T-08 交 C 的工具接入。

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

在同一修订用新目录制备 v2。Windows 通过已核控制通道独立确认构建记录。由 `request` 子命令把已核摘要、构建号、预期修订、类型、来宾和轮次写入不可覆盖的请求文件及同名 `.sha256`。样例用两个 run_id 和同一 build_id。fixture 的 `request` 必须带 `--expect-value`（v1 为 `42`，v2 为 `43`），并显式写 `--payload-machine x86_64 --abi fixture-1`；`collect` 省略 `--out` 时默认写到请求旁的 `collected/<target>/<run>/<build>/`。实际文件路径在本次登记根内，变量由执行者按 §5.1 核实后给出。`$X0Scope` 为新一轮本机材料根，`$ProfileFile` 位于本机登记区，`$VmId` 为选中的逻辑 ID，`$ExpectedSha`、`$SourceRevision` 来自独立生产记录。

**第三步，Windows 调度两个真实试验。** 先跑 B，保留收据并完成消费。A 另起轮次。以下 PowerShell 函数只在当前会话使用。发生意外非零立即停当前试验，保留现场后再按原因决定是否重试。

```powershell
function Invoke-M35TransferCheck {
    param([string[]]$Arguments)
    python -B scripts/aunix_transfer.py @Arguments
    if ($LASTEXITCODE -ne 0) { throw "X0 operation failed ($LASTEXITCODE)" }
}
$common = @("--profile", $ProfileFile, "--target", $VmId)
$producer = @("--build-id", "x0-v1", "--kind", "fixture", "--revision", $SourceRevision,
              "--manifest-sha256", $ExpectedSha, "--payload-machine", "x86_64",
              "--abi", "fixture-1", "--expect-value", "42")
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

**第五步，Spark 的 C 联调。** 在 Spark 的已核本案工具副本中，用 §6.2 第二步生成的同一 v1 字节另开 `c01-tool` 轮次。先用 §5.6 的开发路由执行 `preflight → request → deliver → status`，按第三步的受信夹具消费，再由 Spark `collect`。核对 v1、错误内容、非零、丢答恢复与重收，断线负控优先使用替身。实际参数已同步指南 §6.0。V-11～13 不使用 Windows 中转，也不得以这条通道替代 V-03、04、09。

**证据和测试范围**　记录每轮阶段、双方实际字节、传输时间、目标校验时间、消费时间和结果回收时间。分别列首败和重试。只改独立 Python 工具时做上述专测与真实三机验证。若触及其他入口，先按责任分工协调，追加对应完整固定组。仅选组、编译成功和模拟网络均不得代签 Linux 或产品实跑。无需为本案默认发起完整 ACE、图形或全仓回归。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、V-02 证明目标、请求、来源、独立预期和实际字节一一对应。错误来宾、输入与路径被拒绝。 |
| AC-02 | work | V-03～V-05 真实 B 与真实 A 各完成一次独立交付，收到同版相同内容，首选和切换边界可复核。仅 A 可用时 B 继续待验。 |
| AC-03 | work | V-06～V-08 接收前拒绝、旧版重开、正确重试、幂等与丢答恢复均成立，未改其他来宾、安装或网络。 |
| AC-04 | work | V-09、V-10 实际反向交付成功，结果回收准确区分通过、失败和未运行。样本与真实 SDK、业务结果分别标注。 |
| AC-05 | review | 独立追查正式双路和 C 的实际发起端、一次错目标、一次提交后丢答和一次失败回收。复算独立预期与旧版结果，检查日志无敏感内容、无隐式回退。 |
| AC-06 | merge | 在冻结提交核适用验证并集、正式采用脚本身份和可复建交接。X1～X4 有明确入口与限制，1377、1378 原路保持可用。登记三个位置的材料与清理去向。 |
| AC-07 | work | V-11～13 证明 Spark 通过受控 C 自主交付和收回真实目标结果，拒绝错误身份或摘要，未自动重跑。与正式交付隔离，记录重连和未验边界。 |

## 8. 执行步骤

预定 `plan-1389-dev`，一案一树，按仓内布局 `D:/autostack/.wt/lang-1389/auto-lang` 或已关联的本案专树。主检出维护计划。先登记 `D:/autostack/plan-artifacts/plan-1389/` 及两端实际专用目录、用途、负责人和在途状态。只在专树写代码。远端实施副本必须能对应采用的同一修订。若有任务系统，沿用下列 ID。

- [x] T-01 · work · 可立即开始。核 §4 的现有脚本、1379 身份与三机目录。形成目标映射、请求和结果样例，先交 X1～X4。核 V-01 和 AC-01 的前置，缺端点时继续离线工作。
- [x] T-02 · work · 接 T-01。新增 `scripts/aunix_transfer.py`、`scripts/tests/test_aunix_transfer.py` 和 `scripts/tests/aunix_transfer_fixture.py`。实现配置核对、preflight、seal、request 和基准样本，跑 V-01、V-02，核 AC-01。
- [x] T-03 · work · 接 T-02。在同一工具实现共用接收、独立校验、收据、status 和版本恢复。用隔离替身核 V-06、V-07、V-08，交 AC-03 的离线结果及实际需要补验的分支。
- [ ] T-04 · work · 接 T-03 和三机授权环境。接入 B、A 和显式切换，分别交付 v1，复验坏副本与 v2 恢复。核 V-03、V-04、V-05、V-06、V-07、V-08 和 AC-02、AC-03。先交已验路径，缺任何一路不得整案结清。
- [x] T-05 · work · 接 T-04，反向与回收单测可在 T-03 后先写。实现 return-sdk、collect，完成 V-09、V-10 和 AC-04。核首次失败、实际阶段用时和 X2/X3/X4 接收步骤，回填本案 §9。
- [x] T-08 · work · 接 T-03，回收公共接口与 T-05 协调。复用环境，按 §5.6 补开发端点、状态和收据，核 V-11～13、AC-07。可与 T-04 并行验证，共享脚本串行写入。
- [ ] T-06 · review · 接 T-01～T-05 和 T-08。独立按 AC-01～AC-05、AC-07 复查真实端点与调用、异常结果、回退边界、遗漏项和 SD-01。失败退回对应任务，写复审提交、未覆盖范围与规范影响。
- [ ] T-07 · merge · 接 T-06。按 AC-06 在冻结版本核实际并集和跨案交接，按采用事实更新指南、设计状态和路线。区分长期服务和计划材料，核三机登记与收尾、折叠摘要、归档链接、工作树守卫和批量台账。保留尚被其他案依赖的具名材料须注明负责人、理由和释放条件。

## 9. 复审记录

2026-12-18 · stage: new · PLAN-1389 r1 · outcome: pass · next: work（T-01 先核已有工具、机器身份和登记目录，离线部分可并行）。规划依据为上述两仓基面、用户确认的 B 主 A 备、Design 83 r3 §5.2 与 M3.5 r3 X0。此处仅登记立项，未实施、未连接目标、未运行产品或三机测试。

2026-12-19 · stage: new · PLAN-1389 r2 · outcome: pass · next: work（T-01）。用户批准先建立 C 再调整本案。§5.6、V-11～13、AC-07、T-08 以现有开发通道为基础。基础设施由环境侧实配，工具未开工，保留 drafting、0/8，不代签 B/A、正式 SDK 回传、产品或独立复审。

**C 环境实测 · c01**　Windows 只负责初次配置和发起 Spark 端的验证脚本。Aunix 主动连接 Spark，后续构建、发件、执行、收件均由 Spark 发起。Aunix 的用户服务 enabled、active、linger=yes。仅 Spark 回环出现 22022。空闲时中断本服务主进程，确认监听消失、进入 auto-restart，约 15 秒后重连成功，重启计数 1，复测 `ssh aunix` 成功。隧道密钥在 Spark 执行 `true` 被强制拒绝（exit 1）。未重启 VM，未触及其他会话、网卡、端口映射和防火墙。

| 实测项 | 观察结果 |
|---|---|
| 构建与目标 | Spark ARM64，rustc 1.100.1、Zig 0.17.1，`rustc --target=x86_64-unknown-linux-gnu` 指定 `zig cc -target x86_64-linux-gnu` 包装器，分别编普通程序和 `--test`。均为 ELF64 x86-64 GNU 动态程序。Aunix x86-64、内核 6.18.57、glibc 2.42 |
| 传输与准入 | 程序、测试程序和三个输入加 SHA256SUMS，首次 rsync 0.730s，再次 0.338s，未传变更。错误摘要退出 1，正确摘要及五件逐一通过后提交到本轮 accepted。校验与提交共 0.224s |
| 业务与控制 | 目标机实读 `30 15 -3`，stdout 为 `linux x86_64 total=42`，exit 0，0.284s。错误数字输入准确报错，exit 7。独立副本将和改为 43，预期仍为 42，测试失败 exit 101。正本 4 通过、0 失败、0 忽略，exit 0，0.224s |
| 回收 | SCP 将 4 份报告和摘要表回收到 Spark，1.212s。逐件验 SHA-256 和业务输出。再次核部署摘要、原程序与 4 项测试仍通过。耗时为单次调用含 SSH，非后端性能比较 |

- 两端登记的在途材料分别是 Spark 的 `~/github/plan-artifacts/plan-1389/auto-lang/c01/` 和 Aunix 的 `~/plan-artifacts/plan-1389/auto-lang/c01/`。Spark 持有 `owner.json`、`src/`、`build.sh`、`verify.py`、`results/steps.json` 和 `results/collected/`。Aunix 有 `owner.txt`、已验件和包外结果。本轮输入与验证脚本保留作 T-08 对照，不能在相同已接收目录重跑首次交付。缓存可清，T-07 折叠并按登记清理两端本案目录。
- c01 摘要采用 SHA-256。清单 `202a86d295b42e5f7b978ff976e5435daa359d35cf88c2191720a202ad0238ef`，验证脚本 `8eaa213d7b5632a3d916085fe2b87dcc1a89d344e8768197ab4ebe78a63451c8`，回收报告摘要表 `d05078d7bf502b094ce2b0dbfd712ce4ab9cc7e1363b264b2e2a16c29acb556c`，步骤表 `8dc34e34da45afab7804de8ee0847842d23fd2669775b846560ba6d11d4ad4c7`。不包含实际产品 ABI、Wayland、正式归档安全或丢答幂等验收。

**指南重放 · c02-guide**　第二个独立程序在 Spark 交叉编译，无需参数。逐字运行指南 C 的 Bash 示例，rsync 上传、Aunix 验摘要和执行、scp 回收 rc/out/err 全部成功，stdout 为 `linux x86_64 42`，stderr 空，rc=0。脚本 SHA-256 `15e4236b1b94593c1e15a18fbb83a634b6631dbe25f37d9a4dc1baefe143d85b`（含末尾换行），探针 `a3a4b227563be86c5f100f0b9c15421e1f8f32dc85894e9f5f36a5a2c1873fe6`。材料与 c01 同属 1389，计划根下 Spark 为 `auto-lang/1389-c02-guide/`，Aunix 为 `auto-lang/c02-guide/`，均有 owner.txt，随 T-07 处理。

后续每轮追加任务、V/AC、采用提交、机器与逻辑目标、构建号、轮次、尝试号、方向、方式、独立摘要、命令、返回、阶段时间、旧版重开、回收、未验项和下一步。避免写入凭据、完整账户配置或未经脱敏的日志。

### 2026-12-19 · work · 统一工具、独立审查修复与真实三机验收（部分；B 阻塞）

**身份与版本。** 实施树 `D:/autostack/.wt/lang-1389/auto-lang`，分支 `plan-1389-dev`，原基线 `ccaa2538ba`；收口前重放到 `origin/master@2a482ac023`。初版工具/专测提交 `5fd15bbf19`，说明提交 `74bb52dc08`；独立复审发现结果分类与覆盖缺口后，在 `98a7033e2a` 修复，最终硬化提交 **`a4a968ada8869c51dc2753e56cd10728041f1637`** 通过全部验证并保持工作树干净。最终工具 blob SHA-256 **`3b2662dda2ec9b8d271bc3fe93e038405bd45f82b6b42fec568822385f58b20e`**，fixture `06f3a5977512bd0f8f5fe9c9cf6e5f76d53e17b0ae2ba8b98baf28a63096a1d2`，专测 `fa89cebfd4617b3dabe6309055fde3c8037bcec023ba0ec9e12818a9716902be`；三机独立读取的 helper SHA-256 均等于前者。实施期间 Spark 由环境负责人整体搬到 `~/autostack`（主检出 `/home/zpm/autostack/auto-lang`、本案根 `/home/zpm/autostack/plan-artifacts/plan-1389`）；最终验收全部在迁移后重做，身份仍为 Spark `aarch64`/`SHA256:/jFKwCqMsBhb40xh0duo0Zw+TLgRW22Afvs7UWKuWWA`、Aunix `x86_64`/`SHA256:uG9NejavVUHlJbvPYhYsU7Q2/O9g77zXSHyqp21zRFs`。主机名、地址与密钥未写入仓库。

**独立复审与修复。** 首轮只读独立审查在 `74bb52dc08` 上复跑 38 项专测并发现：`internal_error` 但未取得观测值时会被误判为 `business_fail`；V-13 的离线超时/丢答覆盖不足；传输子进程缺少登记指纹核验、读路径未检查祖先链接、结果文件摘要未绑定已接受载荷、异常文件类型可能使 status 崩溃。这些均在 `98a7033e2a`/`a4a968ada8` 修复并由复审复核；复审确认“实现的部分范围内无剩余阻塞代码缺陷”，并认可 T-05/AC-04（仅显式 relay）与 T-08/AC-07（带 V-13 限制）。修复后无新的代码债务；原 38 例与新增 6 例共同构成 44 例专测。

**离线专测（基线无既有 X0 用例；新增 44 项）。** 三机均运行 `python -B -m unittest discover -s scripts/tests -p "test_aunix_transfer.py" -v`（Windows 为 PowerShell 同命令）。无编译/准备步骤；`suite_wall` 从发现开始到 teardown 结束并在脚本内部计时（未单列发现/清理分项），逐例计时包含 setup/断言/cleanup（含子进程与临时目录）：

| 主机/解释器 | 发现/执行/跳过 | 逐例总时长 | 发现+执行+清理 wall | 进程 wall | 单例最大 | 结论 |
|---|---|---|---|---|---|---|
| Windows Python 3.14.2 | 44/44/3（仅三个 POSIX 链接负控受 Windows 权限限制跳过） | 6.900s | 7.080s | 7.080s | 0.639s | 41 pass + 3 环境跳过；每例 <10s |
| Spark Python 3.12.3 | 44/44/0 | 2.993s | 3.046s | 3.046s | 0.215s | 44 pass；含全部链接与可执行位 |
| Aunix Python 3.13.15 | 44/44/0 | 2.653s | 2.729s | 2.729s | 0.264s | 44 pass；含全部链接与可执行位 |

逐例耗时保存在 `D:/autostack/plan-artifacts/plan-1389/acceptance/logs/unit_{windows,spark,aunix}_timings.json`；最大单例分别为 0.639/0.215/0.264s。覆盖：fixture 文件类型；seal 清单摘要=文件字节 SHA-256、确定性、源变化拒绝、链接/日志/路径注入/大小写冲突/父子路径碰撞；profile 缺身份/重复身份/缺目标拒绝；request 不可覆盖/防篡改/方向用途约束；接收暂存独占、逐件摘要/归档成员/权限/错架构/错摘要拒绝；失败留痕与失败尝试不可复用、旧版重开、并发只提交一次、丢答后重试 commit 与 status 找回仍返回原收据；结果 `internal_error`（含取得观测值之前就失败）严格映射为 `internal_failure`、业务失败单独映射、`value_file_sha256` 必须匹配已接受载荷、异常/非对象 `result.json` 报 `result_invalid` 而非崩溃；collect 通过/失败/未运行/内部失败/无效绑定/待验→完成更新/重复不改写；host key 与 helper 摘要不符拒绝；真实 `SubprocessRunner` 超时、祖先链接读写路径拒绝、C 回环、弱校验和监听负控。测试体逐例均 <10s；Windows 的 3 个跳过在 Spark/Aunix 均实际执行通过。

**真实三机证据（`acceptance/logs/*.json`、`summary.json`、`v07_summary.json`）。**

- **V-01 / V-11 · preflight 与负控。** Windows `preflight --route relay` rc0：`scp_dash3=true`、两端可达、严格主机校验通过；`preflight --route pull` rc2 且 stage=`b_read_access`（Aunix 读不到登记 Spark readiness，未写目标）；Spark `preflight --route dev-tunnel` rc0，回环端点 `127.0.0.1:22022`。隔离负配置三例均 rc2 且未改真实配置：非回环别名在联网前 `preflight` 拒；错误登记主机指纹 `hostkey` 拒；错误登记 CPU `identity` 拒。Aunix `guest-a/vm-a` 清单与 `~/.ssh/known_hosts`、`authorized_keys` 摘要前后完全相同。
- **V-02 · 真实 Spark seal。** 以最终提交修订封 v1/v2：`transfer.json` SHA-256 `1e51293bc688ca26af420beccae3bfcb7bef3549534bf27084239d39ab160fee` / `af5d7b662a7e07ba51c04227f4066ff6e49f9cc0c0ee523fa9a0f1f7b1786b02`；归档 `payload.tar` `bff69089…f5c93e9`（10240B）/ `b9f91cfd…5f7c30f`（10240B）；每版 6 件，含中文/空格/嵌套/空文件/256 字节二进制、`bin/run.sh` executable=true。清单摘要与独立 `sha256sum transfer.json` 一致且不含自身。
- **V-04 · 正式 A（仅 A 腿，不能代替 V-03）。** run `r-a01`，Windows `deliver --route relay --attempt-id a01a --reason "independent A relay comparison leg"` rc0，state=accepted，receipt `922a72c7855acd7a294102c1809382a4ce6daefbd4d803839637a472f7467e22`；status 先 accepted_not_run。Aunix 消费 `--expect 42` 输出 `value=42`、exit 0、result SHA-256 `83fb9e472b46f37af802c66c1057a97af5c43afb50764c81efbc2a53c5ddd05b`；结果出现前 collect rc3 `pending_result`，出现后 rc0 `business_pass`、complete=true，再 collect rc0 `already_collected`。重复 deliver（新尝试 a01b）返回 `already_accepted` 且 receipt 不变；结果文件 SHA-256 与结果目录仍只含 `x0-v1`。最终传输已核登记 host key（`scp -3 -v` 两端指纹）。**B 未证，故 V-04 的 B 对照及 AC-02 不闭合。**
- **V-05 · 权限拒绝边界（不签收为合法换路）。** run `r-authfail01`：`deliver --attempt-id fb1 --route pull` rc2 stage=`transfer`（Aunix 原有受限密钥无法读取 Spark；scp exit 255）；status 报 rejected、`pending_attempts=[]`、failure `fb1/transfer`、accepted=false。按 §5.3 授权/认证拒绝必须停止，本次**没有**为该请求调用 relay，也不把该权限失败当作可换路条件；V-05 的“网络不可达/直连未配置时显式换 A”仍未取得合规实测。
- **V-06 / V-07 / V-08 · 拒绝、重开与恢复。** 真实受控坏副本：Spark `bad/r-bad01` 把 v1 `payload.tar` 截为 100B、保留原始 `transfer.json`；Windows 经 `prepare-incoming`→受登记指纹约束的 `scp -3` 送入 Aunix `r-bad01/incoming/bad01a`，提交 stage=`archive`（`payload.tar length differs from manifest`），status=rejected/failure archive，Aunix `accepted/x0-v1` 与 `results/x0-v1` 均不存在（未启动业务）。离线专测同时覆盖多余/重复/链接/越界成员、大小写、未知架构和发布摘要不符。真实 `r-v07`（C）：v1 接受并消费得 42（receipt `d0ac1f70dd9a2f7b638096cfa3f23fe4b7bdf9888c3fe0e086668e3d87737471`）；错误摘要 v2 deliver 在发送端 stage=`manifest` 拒绝、status=`not_received`；v1 仍可重开得 42；正确 v2 接受（receipt `bf8cdc621d1e5741c574de2550567a5fca1addfb9d1e37edc72f0d0fa25564f2`）并消费得 43；再重开原 v1 仍得 42，两版 status 都 business_pass。并发只提交一次、同号冲突、丢答后 status/重试 commit、失败尝试不可复用由离线专测及重复请求实测覆盖；未注入真实进程级断线。
- **V-09 / V-10 / AC-04 · 反向与回收（仅显式 relay 可签）。** Aunix seal `sdk-fixture`（build `sdk-v1`，manifest `8586cb1464f0cf29f90ee9451107d4f37c9c52d45c70c2152d1e89ca0d84a14a`，value.txt SHA-256 `084c799c…39cc0`），由 Aunix `request --direction aunix-to-spark` 生成 sidecar 后复制到 Windows。run `r-sdk01`：`return-sdk --route direct --attempt-id s01a` rc2 stage=preflight（Aunix→Spark exec/写入授权缺失），status=`not_received`、accepted=false。**另开独立轮次** `r-sdk02`：`return-sdk --route relay --attempt-id s02a --reason "comparison: explicit relay alternative for approved SDK material"` rc0 accepted，receipt `b45e52d50ef9e5c3b0f448c060e3de73013f6a337c3abef6b37c940d5a5f74af`，receiver Spark aarch64、payload_machine=x86_64；Spark 实收 `value.txt` 摘要与 Aunix 源相同（`084c…`）；status accepted_not_run。AC-04 只据此显式 relay 替代路径和 fixture 样例签收；direct 默认路线尚未验证且仍受 Spark inbox 写授权阻塞。collect 的通过/业务失败/内部失败/待验与绑定检查见 V-12。
- **V-12 / V-13 / AC-07 · C 开发路由（V-13 有界）。** Spark 自行 `request --route dev-tunnel`；run `r-c01`：deliver rc0 accepted（receipt `3f0871c9c97d8e620c895ae0bcd0508cdbe35de42a4776a8c8580970892dfc96`），initiator=spark、route=dev-tunnel；status accepted_not_run → Aunix 消费 42 → Spark collect rc0 business_pass；重复 deliver（c01b）为 `already_accepted` 且 receipt 不变，重复 collect 为 `already_collected`，结果目录仍只含 `x0-v1`，业务未重跑。`r-c02`（预期 43）：consume exit 7，status/collect business_fail（collect rc4，receipt `291d6a96…8b0df`）；`r-c03`：`--fail-internal` exit 101，status/collect internal_failure（collect rc5，receipt `3421148a…d5a13`）。错误摘要（全 0）发送端 stage=manifest 拒，status not_received。迁移后服务查询 active/running、MainPID=1217、NRestarts=1、Spark 仅 `127.0.0.1:22022`。V-13 仅由以下证据支持：新增离线真实子进程超时（`timeout` 非成功）和提交后丢答重试 commit/status 恢复、提交前 partial/staged 状态；**未**做传输级断线注入或超时后经接收器状态机的恢复演练。真实重连沿用 §9 同服务 c01 证据（空闲窗口中断约 15 秒自动重连、重启计数 1），本次未再次中断服务。故 T-08/AC-07 仅在该明确边界下签收。
- **B 阻塞与未验项。** 正式 B 拉取未成功，`win_preflight_pull` rc2 `b_read_access` 与 `r-authfail01` 的 deliver rc2 `transfer` 是实测边界；Aunix 只有被 forced-command 禁止执行的隧道密钥，没有 Spark export 读取授权，直送 SDK 也无 Spark inbox 写入授权。AC-02 要求 B/A 两条真实对照，故 AC-02 继续待验，T-04 不勾选，T-06（独立复审最终签收）和 T-07（合并/归档）不能开工。需要环境负责人在空闲窗口给出 Aunix→Spark 的受限只读别名（Spark export/readiness）及单独批准的直送写权限并更新登记；不改密钥授权、网络或安全配置，不以 A 或 C 冒充 B。其他尚未做：真实传输级断线注入、T-05 默认直送路线、独立复审最终签收、跨案最终交接、T-07 清理与 SD-01 决策。本案不改 `scripts/ace_linux_suite.py`，未沉淀 SD-01，交由 T-06 判定。

**T-07 前保留件。** 现场证据统一在 Windows `D:/autostack/plan-artifacts/plan-1389/acceptance/`（90 个日志 JSON + `summary.json` + `v07_summary.json` + `run_acceptance.py`/`run_v07.py`/`time_tests.py`）；Spark `~/autostack/plan-artifacts/plan-1389/{tools,config,export,rounds,inbox,bad,negative,acceptance}`；Aunix `~/plan-artifacts/plan-1389/{tools,config,guest-a,rounds,acceptance}`；早期 c01/c02-guide 随迁移在 Spark `~/autostack/plan-artifacts/plan-1389/auto-lang/`。这些均为本案在途材料，T-07 折叠摘要后删除；无长期服务需撤销（现有共享通道保留）。
## 10. 待澄清事项

- C 的逻辑别名与用户服务已具备；2026-12-19 迁移后仍在，仅回环监听，重连证据沿用 c01。A 中转和 Windows 中转到 Spark 的反向收件已实测。正式 B 仍需环境负责人在空闲窗口给出 Aunix→Spark 的受限只读权限（Spark export/readiness），SDK 直送另需 Spark inbox 写权限；未获授权前 AC-02 维持待验，不用 A 或 C 代签。
- X2 负责人提供可合法交付的真实 SDK 来源及预期，X3、X4 负责人提供可独立验证的发布依据和消费报告。X0 先以受控小样本验证通道，真实库与产品的验收保留在对应计划。
