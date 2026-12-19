---
plan_id: PLAN-1389
status: archived
feature_name: M3.5 X0 · Spark、Windows 与 Aunix 三机部署通道和结果回收
author: [Codex]
created_at: 2026-12-18
updated_at: 2026-12-19
plan_revision: 2
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case]
current_step: 8
total_steps: 8
---

# [PLAN-1389] M3.5 X0 · Spark、Windows 与 Aunix 三机部署通道和结果回收

## 0. 变更摘要

**r2 · 2026-12-19**　用户批准 C 用于日常开发。基础环境已建，Spark 可用 `ssh aunix` 自主上传、执行和取回报告，见[现用指南](../../guides/m35-spark-execution.md#dev-tunnel)与 §9。统一工具的开发和验收仍待执行。T-01～07 保留原编号，新增 T-08，接 T-03 后可与 T-04 并行。首选复用现有服务，不再生成密钥或重建同一监听。

**work · 2026-12-19 · 5089735ffc**　统一工具、fixture 与 46 项离线专测已落地，三文件均经 Windows、Spark、Aunix 复验；最终提交在 44 项基线上加入受限只读 B 入口与“pull 失败不自动 relay”回归。真实 B 拉取、A 中转、C 全链、v1/v2 恢复、受控坏副本、模拟断路后显式换路、SDK 反向 relay 和结果回收均已闭合；B 仅依用户授权新增最小权限只读入口，直送 SDK 默认路线仍缺写入授权并已按显式 relay 限定。T-01～T-05、T-08 工作完成（T-05/AC-04 及 T-08/AC-07 按 §9 限定），交 T-06 独立复审。

正式交付保留 VMware NAT。Windows 负责选择构建和来宾、发起交付与回收结果。默认 B 由 x86-64 Aunix 主动从 ARM64 Spark 拉取。备用 A 由 Windows 用 `scp -3` 中转同一批字节。两路共用对端身份、独立摘要、暂存校验、失败恢复与结果记录。另给 X2 从来宾向 Spark 反向交付已批准 SDK 材料的入口。

## 1. 目标

开发时 Spark 面向获准的 Aunix 独立执行开发轮次，无需 Windows Agent 逐轮调度。正式交付时，执行者在 Windows 指定一次已冻结的构建、一个明确的虚拟机和一个新轮次，即可在这台 Aunix 上取得已核对的候选目录，回收该次消费的状态和结果。须能证明谁向谁传送、哪一件被接收、哪台机器实际消费、失败后上次良品能否重开。用独立小样本先验收，X3、X4 再以真实产品复用。

范围止于隔离的候选部署与结果回收。保留 Windows 原制备、Aunix 现有网络和安装状态。不做镜像、全局安装、正式版本切换、任意远程命令执行器或额外业务守护进程。复用已单独批准的 Aunix 用户级隧道。不得替 X1 判 ABI、替 X2 证明库同源或替 X3/X4 签应用通过。

**调用边界说明（不改变 r2 验收与在途进度）**　Spark 通过 SSH 向 Aunix 交件、执行命令行和无头检查、回收结果。传输成功、进程退出和应用画面分项记录。真实 Wayland 操作与恢复由 Windows 侧 [W3b · OS-102](../../design/strategy/v06-m35-delivery-roadmap.md#w3b) 在来宾控制台完成。X0 无需等图形窗口，也不能用图形通过抵扣 B/A 路由验证。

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

依据 [v0.6 总路线](../../roadmap-v0.6.md#v06-m35)、[Design 83 §5.2](../../design/83-spark-native-linux-and-arm64.md#transfer)、[X0 主排期](../../design/strategy/v06-m35-delivery-roadmap.md#x0)、[三机指南](../../guides/m35-spark-execution.md#transfer)、[规范总览](../../specs/overview.md)和[ACE Linux 制备与验收](../../specs/auto-test-case/ace-linux-suite.md)。基面 auto-lang `e361073e5a`、auto-ui `206f0ad2`，实际开工和验收另记采用提交。用户已选 B 主 A 备并批准立项。此版只做规划，接到实施分派后在 auto-lang 专树执行。

### 4.1 已核事实和仍需现场确认的事项

- 本机 VMware 虚拟机配置为 NAT。物理网络与 VMnet8 分属两个网段，曾有两台不同来宾的租约。历史租约、显示名和能连上 SSH 都不足以证明是本次目标。Windows 的 `scp.exe` 帮助列有 `-3`。Windows 至两端及 C 已连通。B 读取权限、A 双端中转与反向 SDK 写入仍需分别验证。
- [语言套件](../../../scripts/ace_linux_suite.py)的 `check_platform`、`admit_bundle`、`run_bundle` 使用 x86-64 平台、外部 revision 和清单摘要，产出 `result.json`。原交付外层使用 SCP。X0 保留其目录关系、原始文件和摘要，不修改套件或放宽准入。
- [UI 工具准备](../../../../auto-ui/scripts/prepare_autoui_linux.py)的 `ensure_openssl_sysroot` 现有从 Windows 取件逻辑。[Wayland 验收](../../../../auto-ui/scripts/aunix_wayland_suite.py)的 `admit_bundle` 消费独立清单摘要。[单包生产](../../../../auto-ui/scripts/build_aunix_a2r_package.py)会同时产生包目录和外部发布记录。两份文件一起搬运时仍由原发布来源给出预期。
- 先核 `scripts/deploy/` 和本轮已有小工具，只复用契合本案的实现。不要把网站发布、旧固定地址、旧计划缓存、登录凭据或整个仓作为输入。

- C 的实测基线见 §9。Spark 上的两次独立 SSH 连接分别验证隧道对端与开发目标。固定身份、密钥和服务由环境负责人维护。工具只读使用已登记的别名，禁止将机器地址、私钥、授权文件或用户配置复制进仓库。
- 本次已有 Rust x86-64 GNU 目标和宿主 Zig。1386 继续核自己的指纹、版本、实际混合探针与反控。UI-264 通过 C 可确认开发目标的系统代际和库路径，SDK 材料来源、交付权限、加载与产品验证仍归各案。

### 4.2 依赖和写入边界

[1379](1379-m35-spark-host-baseline.md)已归档并交出实际 Spark 身份与可用工具。T-01 复核当前身份，可先做 T-01～03 的本地工作。与 [X1](1386-m35-spark-cross-toolchain.md)、[X2](../../../../auto-ui/docs/plans/archive/264-m35-aunix-sdk-sysroot.md) 并行，先发格式样例。X0 只新增独立工具与专测。X2 负责 SDK 的来源和导入，X3、X4 持有单包、工具包及整批脚本。1377、1378 原路径继续可用，无需等待 X0。避免占用 1380、批量回归或图形专测时段。只访问已分派的三机账户、指定目标和登记材料目录。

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

接收机为 ARM64 Spark，SDK 描述的库仍面向 x86-64 Aunix。把运输方向、接收主机、目标 ABI 分开验证。Spark 先验运输内容，再交 X2 独立检查代际、dev/lib 来源、导入和链接。本案可用非敏感小样本完成真实双向传输，X2 的材料验收单列。向 [X3](../../../../auto-ui/docs/plans/archive/265-m35-spark-counter-cross-package.md) 和 [X4](../../../../auto-ui/docs/plans/archive/266-m35-spark-batch-cross-delivery.md) 交调用、目录、收据及失败恢复例子。设计与路线只在实际采用后回填已验范围和提交。

### 5.6 C · 接入已验证的开发端点（T-08）

**已可直接使用**　读[指南 §6 开发通道](../../guides/m35-spark-execution.md#dev-tunnel)。在有授权的 Spark 用户上下文，`ssh -nT aunix 'uname -m'` 应返回 `x86_64`。端口已就绪时不重复开隧道。检查来宾逻辑 ID、实际系统代际、主机身份和目录。用户 SSH 权限不构成工具可执行任意命令的授权。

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

按[执行指南 §1](../../guides/m35-spark-execution.md)登记三端根和每轮身份，按[§6](../../guides/m35-spark-execution.md#transfer)核权限与别名。下列入口已在 `plan-1389-dev` 的 `a4a968ada8` 实现，完整参数见执行指南 §6.0；实际结果见 §9。T-02 交封装、预期与离线测试，T-03 交收件和状态，T-04 交正式双路，T-05 交反向与回收，T-08 交 C 的工具接入。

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
- [x] T-04 · work · 接 T-03 和三机授权环境。接入 B、A 和显式切换，分别交付 v1，复验坏副本与 v2 恢复。核 V-03、V-04、V-05、V-06、V-07、V-08 和 AC-02、AC-03。先交已验路径，缺任何一路不得整案结清。
- [x] T-05 · work · 接 T-04，反向与回收单测可在 T-03 后先写。实现 return-sdk、collect，完成 V-09、V-10 和 AC-04。核首次失败、实际阶段用时和 X2/X3/X4 接收步骤，回填本案 §9。
- [x] T-08 · work · 接 T-03，回收公共接口与 T-05 协调。复用环境，按 §5.6 补开发端点、状态和收据，核 V-11～13、AC-07。可与 T-04 并行验证，共享脚本串行写入。
- [x] T-06 · review · 接 T-01～T-05 和 T-08。独立按 AC-01～AC-05、AC-07 复查真实端点与调用、异常结果、回退边界、遗漏项和 SD-01。失败退回对应任务，写复审提交、未覆盖范围与规范影响。
- [x] T-07 · merge · 接 T-06。按 AC-06 在冻结版本核实际并集和跨案交接，按采用事实更新指南、设计状态和路线。区分长期服务和计划材料，核三机登记与收尾、折叠摘要、归档链接、工作树守卫和批量台账。保留尚被其他案依赖的具名材料须注明负责人、理由和释放条件。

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

### 2026-12-19 · work · 统一工具、受限只读 B 接入与最终三机验收（work 阶段完成，交 T-06）

**身份与版本。** 实施树 `D:/autostack/.wt/lang-1389/auto-lang`，分支 `plan-1389-dev`，原基线 `ccaa2538ba`，已重放到 `origin/master@2a482ac023` 之上。提交演进：`5fd15bbf19` 初版工具/专测；`74bb52dc08` 指南；`98a7033e2a` 独立审查后的结果分类与传输/读边界加固；`a4a968ada8` 读路径与异常结果加固；`fc7e365250` 受限只读 Spark 入口与 legacy scp；**最终工作提交 `5089735ffc3ee2f7128c61df027730d341a1a88e`**。最终工具 blob SHA-256 **`a9dcf55e5ac60b316f78d0a4993bd436b5299bf5558770d9e7bb99382027cc5f`**，fixture `06f3a5977512bd0f8f5fe9c9cf6e5f76d53e17b0ae2ba8b98baf28a63096a1d2`，专测 `3994cda3d77074717979f9177bb738d5789b7c513766f4523fe47891658011c1`；三机 helper 摘要均为前者。Spark 环境由 `~/github` 迁到 `~/autostack` 后，主检出 `/home/zpm/autostack/auto-lang`、本案根 `/home/zpm/autostack/plan-artifacts/plan-1389`；最终验收全部在迁移后重做。登记身份：Spark `aarch64`/`SHA256:/jFKwCqMsBhb40xh0duo0Zw+TLgRW22Afvs7UWKuWWA`，Aunix `x86_64`/`SHA256:uG9NejavVUHlJbvPYhYsU7Q2/O9g77zXSHyqp21zRFs`。主机名、地址与密钥未写入仓库。

**受限 B 入口（用户授权后的最小权限新增）。** 2026-12-19 用户明确授权新增仅用于 B 的最小权限接入。Aunix 新建专用 ed25519 密钥 `~/.ssh/id_ed25519_m35_spark_b`（公钥指纹 `SHA256:maImRn7khV1SNUW1Zk7nNhCirKEKM0IwlLVx8qPSxXw`，注释 `m35-aunix-to-spark-b-readonly`），新配置 `~/.ssh/m35_spark_b.conf`（SHA-256 `be31a447…18486d`，别名 `m35-spark-b`，无 RemoteForward，复用 `m35_spark_hosts` 的 Spark 主机键）；未改原 `m35-spark.conf`、原隧道密钥或共享服务。Spark `zpm` 的 `~/.ssh/authorized_keys` 仅新增一行：`from="192.168.68.20",restrict,command="/usr/bin/python3 -B /home/zpm/autostack/plan-artifacts/plan-1389/tools/scripts/aunix_transfer.py restricted-read-helper"` + 专用公钥；文件摘要 `91bcf4dc…7374c` → `9418b85b7674bfa9b8d87f850362e0f8b1ceb6b30445d37f98ac3a3dda925897`，行数 2→3。新 `restricted-read-helper` 只接受 `SSH_ORIGINAL_COMMAND` 中单一 `scp -f` 源模式（客户端用 `scp -O` legacy 协议），只允许 `export/readiness.txt` 与 `export/<安全 build_id>/{transfer.json,payload.tar}`，且逐级拒绝链接。实测允许读取 readiness 的 SHA-256 `8d24178f…8d649`；非 scp 命令（`/bin/true`）rc2，路径越界 `config/spark.profile.json` rc1，写方向 scp rc1 且 Spark 写目标不存在（`access_gate_*.json`）。Aunix profile 的 `spark.from_guest` 更新为 `m35-spark-b`、`ssh_config` 指向新配置；旧 `m35-spark` 隧道别名仍留给共享服务。**T-07 必须清理该临时授权**：该 forced command 的用户密钥/别名/authorized_keys 行指向收获后将删除的 plan-artifacts 助手路径；要么由环境负责人以稳定长期入口接管，要么删除新 key/conf/authorized_keys 行并恢复 Aunix profile 对 poll 的入口，不能留下悬空授权。现场只保留公钥指纹与元数据摘要。

**独立复审与修复。** 只读独立审查在 `74bb52dc08` 上复跑初版 38 项专测，发现：`internal_error` 但未取得观测值时误判为 `business_fail`；V-13 的离线超时/丢答覆盖不足；传输子进程缺少登记指纹核验、读路径未检查祖先链接、结果文件摘要未绑定已接受载荷、异常文件类型可能使 status 崩溃。依次在 `98a7033e2a`、`a4a968ada8` 修复并由复审复核（确认已实现部分无剩余阻塞代码缺陷）：passed-only 观测值判定；`value_file_sha256` 绑定 receipt 载荷；非对象/异常 `result.json` 在 status 报 `result_invalid`（collect 的准备阶段若 result.json 是目录会 fail-closed exit2，不误报成功；此为 2026-12-19 复审注记的非阻塞边界）；失败尝试不可复用；祖先链接读写检查提前；rsync/scp/scp -3/collect 传输均核登记 host key 指纹；非 ASCII sidecar UTF-8。随后 `fc7e365250` 新增受限 read gate/legacy scp，`5089735ffc` 新增“pull 失败不自动 relay”回归测试；最终提交的 T-06 独立复审见下一条。

**离线专测（基线无既有 X0 用例；新增 46 项）。** 三机命令 `python -B -m unittest discover -s scripts/tests -p "test_aunix_transfer.py" -v`（Windows 为 PowerShell 同命令）。无编译/准备步骤；`总例时` 是逐例套装计时和；`套件 wall` 从发现前到 teardown 结束、`进程 wall` 含脚本加载（发现/清理未再分列）。Windows 外层的环境级生命周期花费未逐项计时，不另行估计。

| 主机/解释器 | 发现/执行/跳过 | 总例时 | 套件 wall | 进程 wall | 单例最大 | 结论 |
|---|---|---|---|---|---|---|
| Windows Python 3.14.2 | 46/46/3（三个 POSIX 链接负控因 Windows 权限跳过） | 7.099s | 7.263s | 7.264s | 0.673s | 43 pass + 3 环境跳过；每例 <10s |
| Spark Python 3.12.3 | 46/46/0 | 2.945s | 2.996s | 2.996s | 0.237s | 46 pass；含全部链接、执行位与 B gate |
| Aunix Python 3.13.15 | 46/46/0 | 2.361s | 2.428s | 2.428s | 0.215s | 46 pass；含全部链接、执行位与 B gate |

逐例耗时在 `acceptance/logs/unit_{windows,spark,aunix}_timings.json`；最大单例 0.673/0.237/0.215s。覆盖：fixture 类型；seal 清单摘要=文件字节 SHA-256、确定性、源变化拒绝、链接/日志/路径注入/大小写冲突/父子碰撞；profile 缺身份/重复身份/缺目标拒绝；request 不可覆盖/防篡改/方向用途；接收暂存独占、逐件摘要/归档成员/权限/错架构/错摘要拒绝；失败留痕与失败尝试不可复用、旧版重开、并发只提交一次、丢答重试 commit 与 status 找回；collect 通过/失败/内部失败/非对象与无效值绑定、待验→完成更新、重复不改写；host key 与 helper 摘要不符拒绝；真实 SubprocessRunner 超时、祖先链接读写拒绝、B gate 白名单及负控；C 回环/弱校验；**pull 失败不自动选 relay**（显式 relay 另起尝试由 V-05 实测）。

**真实三机证据（最终 110 个 JSON 日志、`summary.json`、`v05_summary.json`、`v07_summary.json`）。**

- **V-01 / V-02 · 身份、预检与真实 seal。** Windows `preflight --route relay` rc0（`scp_dash3=true`、两端可达、严格主机校验）；`preflight --route pull` rc0 且 `guest_can_read_spark=true`、readiness SHA 匹配；Spark `preflight --route dev-tunnel` rc0（回环 `127.0.0.1:22022`）。隔离负配置三例 rc2 且真实配置/Aunix 清单前后不变：非回环别名 `preflight`、错误主机指纹 `hostkey`、错误 CPU `identity`。以最终提交修订封 v1/v2：manifest SHA-256 `96fd00324ea2b0bd866f05f769ac5f6e8ce58c91141304878be145c35eb96200` / `27d83597174197c593149179303f46f16eccf872a2ddc8f8786720340277a7d7`，归档摘要/长度与清单一致；6 件含中文/空格/嵌套/空文件/256B 二进制，`bin/run.sh` executable=true；独立 `sha256sum transfer.json` 与摘要一致且不含自身。
- **V-03 / V-04 · 真实 B 与真实 A 对照（已闭合）。** **B** run `r-b01`：Windows `deliver --request b01 --attempt-id b01a`（默认 pull）rc0，state=accepted、route=`pull`、initiator=`aunix`，receipt `b9964b36a8a25b38555f1bd29868f61040a4eac59b49f54265070d314bfdd979`；status 先 accepted_not_run，Aunix 消费 `--expect 42` 输出 `value=42`、exit 0，collect `--require-result` rc0 business_pass，status 最终 business_pass。**A** run `r-a01`：Windows 显式 `--route relay --attempt-id a01a --reason "independent A relay comparison leg"` rc0，state=accepted、route=relay、initiator=windows，receipt `d9e5e24d646621112cf5a5fb5964b1c751bc525d408e52a13b8e9941deb578c4`，同样消费 42，结果 SHA-256 `e1a52336…4de7`；collect 前 rc3 pending、后 rc0 business_pass 且重复 collect `already_collected`；重复 deliver（a01b）返回 `already_accepted` 且 receipt、结果文件摘要与唯一 `x0-v1` 结果目录未变。B 与 A 的 accepted 载荷树 6 文件逐项 SHA-256 完全相同（`a01_payload_tree`/`b01_payload_tree`），manifest/archive 摘要同源；两者为独立 run、同一 build/target，Windows 仅调度 B 而 relay 经其 `scp -3` 并受登记 host key 指纹约束。
- **V-05 · 模拟 B 不可用后的显式换 A（已闭合）。** run `r-v05`：临时仅把 Aunix profile 的 `spark.from_guest` 换成不存在的 `m35-spark-unavailable`（隔离配置替身，不改密钥/网络/服务）；同请求 `deliver --attempt-id v05a --route pull` rc2 stage=`alias`，status rejected、accepted=false、failure `v05a/alias`。恢复原 profile（随后 pull preflight 再次 rc0）后，对同 request_id、同 build x0-v1、同 target 显式新尝试 `--attempt-id v05b --route relay --reason "B direct alias unavailable in isolated outage simulation; same version/target, explicit relay"` rc0 accepted（receipt `51bba4e45623888f2b4068414418bc5116a0996b522838737629331fc0f4341a`），status accepted_not_run、attempt=v05b、route=relay。首败与新尝试均留存，无隐式回退；另测身份/授权/内容边界：非回环/错主机/错架构 preflight 负控、B gate 拒绝非 scp/越界/写（rc 非 0、写入不存在）、错摘要 stage=manifest 与坏归档 stage=archive，均无自动 A 调用。V-05 历史中“授权拒绝后换 A”不成立，已更正；现仅用隔离 alias 不可用模拟。
- **V-06 / V-07 / V-08 · 拒绝、恢复与版本保旧（已闭合）。** 实传坏副本：Spark `bad/r-bad01` 截 payload.tar 为 100B、保留原 transfer.json；Windows 经 prepare-incoming→scp -3 把坏件送 Aunix `r-bad01/incoming/bad01a`，stage=`archive`（`payload.tar length differs from manifest`），status rejected、accepted/results 不在、未启消费者。`r-v07`（C）：v1 接受并消费 42（receipt `e52b76bc…8c01`）；错误摘要 v2 发送端 stage=manifest、status not_received；仍接受的 v1 再重开 42；正确 v2 接受（receipt `a61530c5…225b`）并消费 43；重开原 v1 仍 42，v1/v2 status business_pass。并发提交唯一、同号冲突、丢答重试 commit、status 找回、失败尝试复用拒绝均由离线专测与重复请求实测覆盖；未注入真实进程级断线。
- **V-09 / V-10 / AC-04 · 反向与回收（显式 relay 有界）。** Aunix seal sdk-fixture：manifest `abd83e7808b9fba8551549694ef8a13c03454dfb73e4e4ec168def3f672a4d0a`，value.txt SHA `084c799c…39cc0`；request 由 Aunix `--direction aunix-to-spark` 生成并带 sidecar 复制到 Windows。`r-sdk01` direct attempt `s01a` rc2 stage=preflight（受限只读 gate 不允许辅助入口；Aunix→Spark 写入未授权），status not_received。独立轮次 `r-sdk02` 显式 relay `--attempt-id s02a --reason "comparison: explicit relay alternative for approved SDK material"` rc0 accepted（receipt `4f8cf64e0265df9097b152a5f69cbc4640964c50567e200dff35c52ba563812a`），receiver Spark aarch64、payload_machine=x86_64、Spark 实收 value SHA 与源一致，status accepted_not_run。AC-04 只按显式 relay 替代与 fixture 样例签收；直送默认路线未验且缺写入授权。collect 的通过/业务失败/内部失败/未执行/错绑定/待核准更新覆盖见 V-12 与离线专测。
- **V-12 / V-13 / AC-07 · C 开发路由（V-13 有界）。** Spark 自主 `request --route dev-tunnel`。`r-c01`：deliver rc0 accepted（receipt `8455f625da0cdfabdf5928a340850298f2d7ad297a75a8e4e5f2b547d02b6c24`），initiator=spark、route=dev-tunnel；consume 42 → collect rc0 business_pass；重复 deliver/collect 返回 already_accepted/already_collected 且 result 目录仍仅 x0-v1，未重跑。`r-c02`（expect 43）consume exit 7 → status/collect business_fail（collect rc4，receipt `e71f7371…925ab5`）；`r-c03 --fail-internal` exit 101 → status/collect internal_failure（collect rc5，receipt `5c4bcce4…d1073`）。全 0 错误摘要发送端 stage=manifest、status not_received。迁移后服务 active/running、MainPID=1217、NRestarts=1、仅 Spark 127.0.0.1:22022。V-13 支持仅限：新增离线真实子进程超时（timeout 非成功）、提交前 partial/staged 状态、提交后丢答重试 commit 与 status 恢复；**未**做真实传输级断线注入/断线后经状态机恢复演练；真实自动重连沿用同服务 c01 证据（空闲窗口中断约 15 秒、重启计数 1），本次未再次中断服务。因此 T-08/AC-07 仅在该明确边界下签收。
- **收尾边界。** 工作阶段所有 work-owned 检查（V-01～V-13 与 AC-01/02/03/04/07，其中 V-13/AC-07 与 AC-04 按上述限定）已具证据；随后经 T-06 独立终审（`a447af39cc`，pass）和 T-07 归档关闭，详见下两段回执。SD-01 不沉淀：本案未改 `scripts/ace_linux_suite.py`，T-06 判定只留指南。没有剩余 work-owned 阻塞。T-07 已清理：三机 plan-artifacts 现场（包括 110 个日志/摘要/source/临时 export、bad、negative、requests、collect 目录与时间脚本）及**本次新增的临时 B 只读授权**（Spark authorized_keys 新行、Aunix 新 key 与 `m35_spark_b.conf`、profile 回退/转交所有者）；原共享隧道服务、原 c01/c02-guide 证据的清理按原规则。

**T-07 前保留件。** Windows `D:/autostack/plan-artifacts/plan-1389/acceptance/`（110 JSON logs + summary/v05/v07 + scripts）、`config/`、`tools/`、`access/`；Spark `~/autostack/plan-artifacts/plan-1389/{tools,config,access,export,rounds,inbox,bad,negative,acceptance}` + 临时 authorized_keys 行；Aunix `~/plan-artifacts/plan-1389/{tools,config,guest-a,rounds,acceptance}` + 新 key/配置。所有均为本案在途材料，T-07 折叠摘要后清理；原共享通道与未改动的账号配置保留。

2026-12-19 · stage: review · PLAN-1389 r2 · outcome: **pass** · reviewed_commit: `5089735ffc3ee2f7128c61df027730d341a1a88e` · review_commit: `a447af39cc83e0b0408eb9b0d7b59af635408669` · reviewer: independent `x0-final-reviewer`（非实现作者，只读复审；未改实现/测试/指南/远端；本机重跑 Windows 46 项专测 43 pass/3 环境跳过/0 fail）。正式 [final review](../../reviews/plan-1389.md) 覆盖 AC-01/03 全量、AC-02（B/A/V-05 alias 模拟）、AC-04（仅显式 relay fixture 有界）、AC-07（V-13 仅离线超时/partial/丢答+复用 c01 重连，未新断线）与 AC-05（独立追查，错目标为隔离双目标负控）；无阻塞 finding；AC-06/T-07 尚待 merge。**SD-01 不沉淀正确**：未改 `scripts/ace_linux_suite.py`/specs，空 spec 字段保持，实际用法留指南。T-07 义务：先按 main 方案合入当前 origin（保留 main `44fd` 最终计划，不采用分支 311 行旧副本）并核集成后验证并集；清理临时 B key/alias/authorized_keys 行并恢复 Aunix profile（先撤授权再删 plan-artifacts）；折叠并删除三机现场后归档。下一步 T-07 merge。

2026-12-19 · stage: merge · PLAN-1389 r2 · outcome: **pass** · reviewed_commit: `5089735ffc3ee2f7128c61df027730d341a1a88e`（final review `a447af39cc`，pass）· delivered merge on master: `a8a55c813dcbe7dfd130980091ad9b48017d1998`（原 `master@166b7142ce` 上 fast-forward，整合 `origin/master@a2aaf4accb` 的并集；三个实现/测试 blob 与 reviewed_commit 逐字节相同；整合树复跑 Windows 46 项专测 43 pass/3 环境跳过/0 fail，6.158s，独立复审另跑 6.935s）。正式 [交付报告](../../reports/plan-1389.md) 已发布；Design 83、M3.5 路线与 v0.6 roadmap 的 X0 状态/链接更新为已归档并保留限制；指南 §6.0 更新归档链接与 B 只读入口边界。AC-06 集成并集、正式采用脚本身份/复建交接、三机清理与归档完成；AC-01/02/03/05 及 AC-04/07 仅按复审有界范围成立。**清理回执：** 临时 B 只读授权已先撤销：Spark `zpm` 的 `authorized_keys` 新行移除、2 行、SHA-256 恢复 `91bcf4dcef2c97db3f8866c3688459a5ff1a883bc1ef2f7e7cc522e9a4f7374c`；Aunix 专用 `id_ed25519_m35_spark_b(.pub)` 与 `m35_spark_b.conf` 删除，`.ssh` 清单恢复；旧 C 隧道从 Spark `ssh -nT aunix id -un` 仍返回 `visus`（rc0）。三机本案材料删除：Windows 164 文件/485,268 B，Spark 927 文件/76,804,922 B，Aunix 135 文件/17,223,577 B；无保留件，登记表 `.retention/policy.json` 以 deleted-at-merge/no holds 刷新。`wt-guard.ps1` 对 `D:/autostack/.wt/lang-1389/auto-lang` 输出 clean 后，工作树已移除、`plan-1389-dev`（已合入 `a8a55c813d`）已删、空组目录移除。归档提交：`b2460ef5825ea3f5131279d3fdf53e04856cb2c4`（`docs(m35): archive X0 delivery and publish verified report (Plan 1389)`）；归档链接、任务 8/8、status archived 与报告均已复验。最终计划/报告/复审文档哈希及本记录所用清理字段由 `.retention/policy.json` 台账保存。
SD-01 不沉淀正确：`scripts/ace_linux_suite.py`、specs 未改，spec 字段保持空。批量核对：1389 非 10 的倍数且不以其单案达到具名里程碑，未触发新的 `cargo t all`；已有 `.last-batch-regression.json` 不改。

## 10. 待澄清事项

- B 的临时受限只读入口已于 2026-12-19 按用户授权新增并实测；Aunix 专用 key/conf、Spark `authorized_keys` 新行和 profile 改动均由 T-07 负责清理或以稳定长期入口移交，不得留下指向已删 plan-artifacts 的悬空命令。原 C 共享隧道仅在回环监听，重连证据沿用 c01。SDK 直送（Aunix→Spark 辅助入口/写入）仍未授权，保持未验；AC-04 仅按显式 relay 与 fixture 样例签收。
- X2 负责人提供可合法交付的真实 SDK 来源及预期，X3、X4 负责人提供可独立验证的发布依据和消费报告。X0 先以受控小样本验证通道，真实库与产品的验收保留在对应计划。
