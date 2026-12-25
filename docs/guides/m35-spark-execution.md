# M3.5 · Spark 计划执行指南

**M3～M13 从[里程碑交接](#w-handoff)开始。** 普通来源计划只在 Spark 本机验证，记录两端影响即可复审归档。§5～6 用于制备、交付或目标现场专项，§8 的 D0 协议供定向请求。无需为每份来源案连接 Windows 或 Aunix。

## 1. 接手单案

1. 先在主检出读计划的仓名、编号、修订、状态、§8 与 §9。核实际分支、主线采用提交与同组依赖。只有该案执行者写本案代码，进度留主检出。一个计划只用一套实施树和分支。Spark 若通过独立检出工作，先核负责人已采用的同步方式与目录映射，避免 Windows 与远端各有一份可修改实现。未同步修改不能用另一个检出的提交号代替。 当前 Spark 主检出在 `~/autostack`，在途树也可能位于 `~/.codex/worktrees`。先用 `git worktree list` 确认原树，禁止因示例路径不同再开一份。
2. 使用已获准的账户、原生终端和图形会话。缺机器或依赖时记录具体前置，继续本地静态调查和可独立的原目标对照。不自行开通账户、升级驱动、改变系统设置或停止其他人的进程。保持原有 Windows 和 Aunix 开发任务。Windows 严禁执行任何 Linux/WSL 腿。
3. 建立本案材料登记。语言仓归 `D:/autostack/plan-artifacts/plan-<编号>/`，按仓、平台和轮次区分。Spark 只用经确认并登记的本案远端暂存映射。下文 `M35_SCOPE` 是此映射在当前机器上的绝对路径，由分派方提供。常规构建使用专树默认 target，确需独立缓存时放本案登记路径。脚本、日志与额外副本不得散落在仓中。禁止在 worktree 内建立目录链接。禁止把账号、令牌、完整环境表或个人路径清单提交给仓库。
4. 用下段初始化独立 Bash 会话。按当前计划换 `PLAN_NO` 和 `RUN_ID`。运行前人工核对工作树、登记路径、负责人及同组仓身份。UI 案在 auto-ui 根执行。命令失败时查看 `.rc`、`.out`、`.err`，完成归因再用全新轮次继续。保留失败样本。

```bash
set -euo pipefail
: "${M35_SCOPE:?need registered absolute plan scope}"
: "${PLAN_NO:?set assigned plan number}"
: "${RUN_ID:?set a new round name}"
case "$M35_SCOPE" in /*) ;; *) exit 2 ;; esac
[[ "$RUN_ID" =~ ^[a-zA-Z0-9_-]+$ && "$PLAN_NO" =~ ^[0-9]+$ ]]
[[ -d "$M35_SCOPE" && "$(pwd -P)" == "$(git rev-parse --show-toplevel)" ]]
git branch --show-current
git rev-parse HEAD
git status --short
P="$M35_SCOPE/$PLAN_NO-$RUN_ID"
mkdir -- "$P"
run_m35() {
    local name="$1" rc=0
    shift
    [[ "$name" =~ ^[a-zA-Z0-9_-]+$ && ! -e "$P/$name.out" ]] || return 2
    "$@" >"$P/$name.out" 2>"$P/$name.err" || rc=$?
    printf '%s\n' "$rc" >"$P/$name.rc"
    printf '%s exit=%s\n' "$name" "$rc"
    return "$rc"
}
```

在 Spark 的原生终端执行上述步骤，普通用户核 `uname -m`、`rustc -vV`、实际 ELF、系统发行版和物理机器来源后再计为 Spark。仅凭主机名、容器标签、目标参数或 Linux 文件后缀不足以证明实机。进入 SSH 后若没有可用的图形会话，命令行工作可继续，真实图形另排。脚本遇预期失败时可用 `if run_m35 ...; then ...; else ...; fi` 捕获退出并核具体原因。避免用 `|| true` 抹掉失败。

### 1.1 从新检出核对规划版本

2026-12-18 首次联合推送前，两仓以保留合并结构的方式同步了远端 master。部分计划 §4 记录的是同步前的本地提交号。下表按原提交主题和实际差异核对，供新检出定位同一工作节点。正式执行须另记实际采用的完整提交、锁文件和本机证据。不要把历史计划的静态调查当成当前缺陷。

| 仓库 | 计划引用的旧编号 | 同步后的对应提交 | 适用计划 |
|---|---|---|---|
| auto-lang | `b18d7d97e5` | `13ca7c72d8` | Lang-1379～1385、UI-263 |
| auto-lang | `a335a06856` | `3bbc1af5f0` | Lang-1386、UI-264～266 |
| auto-lang | `e361073e5a` | `31eebbbf17` | Lang-1389 |
| auto-ui | `3ca8f89b` | `3ca8f89b` | UI-263 的原始对照，编号不变 |
| auto-ui | `58e9dc58` | `3a8ef7df` | UI-264～266 |
| auto-ui | `206f0ad2` | `708bec39` | Lang-1389 |

重放后的语言仓节点包含 `cc5db864c9` 的平台 I/O 和 F0 变更，UI 仓重放节点包含 `3c249287` 的 X11 和 ui980 变更。两组新旧节点的文件差异各限于对应远端补丁。新机接手应从包含本批计划的最新已采用版本开工，表中节点只作追溯。

<a id="groups"></a>

## 2. 逐级验证

- **入口还未可用时**　按各计划 §6 用 `cargo metadata`、`cargo check` 和已定位目标做小范围诊断，先核能否准备。它们不能代替固定组。`cargo t` 通过 `scripts/full-regression-driver/src/main.rs` 调 `scripts/fixed-tests.py`。规划基面已有 `ace-syntax`，没有承诺 Spark 的全部组都能运行。新增选择器必须先经 1381 注册和校验。
- **准备与执行**　同一平台、输入、组集合用同一 manifest。下面以 1381 的一个现有目标为例。只读预览不会构建。显式准备成功后再运行。多个组须核实际选择及使用的工具，不能在同一输出目录混合两轮结果。混合 Case 清单不得带 Rust 测试名过滤。
- **真实结果**　核发现数、实际执行、条件排除、跳过、未声明、未执行、原始错误与重放。检查子程序是否因缺工具提前返回。读 `results.json`、`report.json` 或本阶段真实输出。旧 `ace-linux` 只接受 x86-64 的独立包。原生用例未注册前不接受虚构命令。首个明确信号比父进程退出码更重要。

```bash
groups=(ace-syntax)
run_m35 selection python3 -B scripts/fixed-tests.py "${groups[@]}" --select-only
run_m35 prepare cargo t "${groups[@]}" --prepare-only --out "$P/prep"
test -s "$P/prep/prepared.json"
run_m35 verify cargo t "${groups[@]}" --run-prepared "$P/prep/prepared.json" --out "$P/verify"
```

**失败顺序**　依次区分依赖路径与锁、工具架构、编译、链接、程序装载、权限、业务值、资源回收和报告。只改一个条件并保留同源正控。架构不符时在运行前拒绝，显示错平台不等同于测试成功。每次修改后做定向检查和实际职责组，独立复审后 merge 验冻结并集。不要把完整 ACE、性能或图形全量加入每案。十号和具名里程碑的批量收据由主检出单实例核，Spark 日常结果不抵扣 Windows 批次。

<a id="identity"></a>

## 3. 一次交接需要哪些信息

| 字段 | 记录方法 |
|---|---|
| 输入 | 仓与计划修订号、完整提交、工作树状态、锁与依赖仓摘要、suite/case/check、虚拟路径、兄弟文件、预期和能力 |
| 构建 | 宿主、输出目标、ABI、版本与特性、profile、缓存状态、工具链、库与链接来源、完整命令、产物 SHA-256 |
| 运行 | 实际 CPU、OS、页大小、可执行格式、后端、显示协议、渲染器、真实业务值/双流、错误阶段与回收 |
| 统计 | 选择与排除原因、准备/执行/收尾、样本和量纲、首败/重放、受影响的兄弟路径、未验原因和负责人 |

`readelf -hW` 查看架构和格式，`readelf -lW` 看解释器，`readelf -dW` 看动态依赖，`sha256sum` 绑定内容。脚本或 wrapper 要追到实际子程序，不能只检查外层。首轮副本改一个输入，确认校验器能识别错误。主机资源状态只取所需数值，不输出敏感环境。

## 4. 主检出簿记与交接

每个 T 项在 §9 写 V/AC、采用提交、命令、必要数值、正负控、首次失败、重放及下一位可执行的动作。额外写清谁拥有当前共享文件、何时可接手。未验项禁止勾选，未批准扩面回 §10 的对应负责人。复审逐项从输入追到消费者，核缺口与假通过。归档折叠摘要和重建方法，核对本地及远端实际落点和留存，按仓内守卫及登记规则清理。不能仅把远端路径留给下一案。 Windows 普通待验只在原案 §9 登记一次。原树清理前必须确认 W 负责人能从受版本控制的来源重建输入，不能只留本机临时目录。

<a id="cross"></a>

## 5. X1～X4 两机交接

[联合排期](../design/strategy/v06-m35-delivery-roadmap.md#cross) · [设计依据](../design/83-spark-native-linux-and-arm64.md#cross) · [UI 实包](../../../auto-ui/docs/design/autoui/m3-linux-runtime-and-delivery.md#m35-cross)

**2026-12-19 · Spark 上复用 1386 / UI-264 的交付。** 早期进度记录中的 VMware 私网地址超时保留作首败。现在从 Spark 使用 [C 开发通道](#dev-tunnel)，先运行 `ssh -nT aunix 'uname -sm; readlink -f /run/current-system'`，核实际来宾、`Linux x86_64` 和系统代际。不要再从 Spark 直连历史私网地址。若在途 worktree 早于本说明，在 Spark 上读主检出的 `~/autostack/auto-lang/docs/guides/m35-spark-execution.md` §6，计划进度仍看各仓主检出。无需为读取文档而改动或重置实施分支。

- **[1386 已归档](../plans/archive/1386-m35-spark-cross-toolchain.md)**　Aunix 上四个 v19 探针和 v20 混合变体分别通过 42、43 及错误摘要拒收。后续按采用版本用 `scripts/aunix_cross.py` 重建工具并复核指纹，勿依赖已清理的计划目录。
- **[UI-264 已归档](../../../auto-ui/docs/plans/archive/264-m35-aunix-sdk-sysroot.md)**　已核同源 OpenSSL 3.6.5 开发头和库、交叉链接与实际装载。后续按采用的系统代际与独立摘要导入和核验 SDK。不同计划使用独立材料目录，错开来宾窗口。

以下是四案的接口约定。X1、X2 以已归档版本和实际工具为准，X3、X4 按各自计划推进。每一步只把已核内容交下游。下游试接可以用明确标记的阶段版本，最终签收必须按实际采用提交和输入复核。

### 5.1 先认清三个位置

| 位置 | 准备工作 | 允许计入的证据 |
|---|---|---|
| Windows | 按原入口准备同源对照，记录锁、工具版本和产物身份 | Windows 制备与 Windows 回归。Linux 程序留在专用 Linux 机器运行 |
| Spark | 按 §1 核主机和专树，检查原生生成工具、Rust 目标标准库和 ARM64 Zig | 本机原生程序、发射、交叉编译与 ELF 静态核查。模拟器不能签 Aunix 的运行结果 |
| Aunix | 分别登记本案目录、来源与系统代际，经 SSH 核 x86-64、解释器、运行库和非图形结果 | Windows 侧 W3b 经 VMware 控制台核来宾会话、图形行为与恢复。禁止在目标机现编应用 |

按环境分别初始化 §1。每轮使用新的 `RUN_ID`。在 Spark 约定 `AUTO_LANG_ROOT` 为实际采用的语言仓绝对路径，`ZIG` 为已验 ARM64 程序，`TC` 指本机生成的 `toolchain.json`，`SDK_ROOT` 是本案已导入的目标依赖目录，`SDK_SHA256` 是从批准的接收记录独立取得的清单预期。UI 专树命令从 UI 根运行。禁止从不明目录搜索同名模块。Aunix 中 `PAYLOAD` 是本轮经核验的收件目录。变量只在相应阶段需要。

### 5.2 首版接口与写入者

| 输入 | 生产和读取 | 必须提供的字段与检查 |
|---|---|---|
| X1 工具 | Lang 的 `scripts/aunix_cross.py`，配置与核验入口供 X2～X4 共用 | `schema_version=1`，平台 host、rust_target、zig_target、abi，Rust 与 Zig 的版本及文件摘要，模板版本、实际包装器相对路径与摘要，工具指纹。记录实测 linker 和参数 |
| X2 目标依赖 | UI 的 `scripts/aunix_sdk.py`，生成 `sysroot-manifest.json` | `schema_version=1`，target、abi、系统代际、Nix 来源和锁、dev/lib 输出关系、文件表和版本依赖。文件表按相对路径升序，含来源、字节数和 SHA-256。独立记录清单字节摘要 |
| X3 单包 | UI 的 `scripts/build_aunix_a2r_package.py` | 在构建侧绑定源、锁、依赖、host 工具、X1 指纹、X2 清单摘要、特性、真实目标产物和发布记录。保留 OS-099 已消费的原包格式与独立发布凭据 |
| X4 整批 | UI 的 `scripts/prepare_autoui_linux.py` 和拟增 `scripts/build_aunix_batch.py` | 每件记录类型、配置、相对路径、内容和凭据摘要、来源、校验状态。汇总缺件和失败。只有必做项齐全才交 S4e 复核 |

**共同目标**　Rust 使用 `x86_64-unknown-linux-gnu`，Zig 使用 `x86_64-linux-gnu.2.42`，包 ABI 使用 `x86_64-unknown-linux-gnu.2.42`。不同字段按含义对照。实际 ELF 的架构、解释器、NEEDED、符号需求和运行库兼容性都要单验。SDK 仅补目标库，不能覆盖 Zig 基础 libc，不能从 Spark 宿主自动补库。

首版拟采用 `aunix_cross.target_env(toolchain, zig)` 返回已验证的环境增量与 linker 路径，`aunix_sdk.target_env(sysroot, sdk_sha256, target)` 返回已验目标库环境增量。X1 在 T-02、X2 在 T-03 分别交完整参数示例和错误处理测试。两个环境增量只合入目标进程的环境副本。同名值冲突须报错。若实施中签名有变，先同步本节和两个调用方。X3、X4 用显式指定的仓根加载已采用版本。拒绝任意清单命令、未知模式、重名和越界路径。实际工具位置随宿主核定。语义指纹绑定内容与生成参数，绝对路径、时间戳单独记录。搬迁时重新配置并核对语义指纹及本轮实际字节。各案不复制其他计划的临时路径。

### 5.3 UI 实施树的预检示例

先完成 §1 初始化。仅在 X1、X2 对应接口落地并已准备来源后使用。X1 自测与下面命令使用不同轮次。若只做 X2 离线验证，可单独运行最后一条。

```bash
run_m35 lang git -C "$AUTO_LANG_ROOT" rev-parse HEAD
run_m35 configure python3 -B "$AUTO_LANG_ROOT/scripts/aunix_cross.py" configure \
  --zig "$ZIG" --out "$P/cross-tools"
TC="$P/cross-tools/toolchain.json"
run_m35 verify_tools python3 -B "$AUTO_LANG_ROOT/scripts/aunix_cross.py" verify \
  --toolchain "$TC" --zig "$ZIG"
run_m35 verify_sdk python3 -B scripts/aunix_sdk.py verify \
  --sysroot "$SDK_ROOT" --sdk-sha256 "$SDK_SHA256"
```

### 5.4 收件和退回

1. 生产者写明源提交、锁、命令、工具与 SDK 指纹、目标和输出相对路径、大小和内容摘要。可信预期从独立的交接记录取得，禁止在收件处重算同一份可变内容作为预期。交给 VMware 来宾时按 [X0 三机流程](#transfer)核准路径，无需预设网络地址。
2. 接收者先验清单来源、路径边界、文件集合、每件内容与实际架构，再执行包内脚本或二进制。先查 X1、X2 小探针，再将 X3、X4 受影响的真实窗口交 W3b。图形可预约同一时段顺序执行，避免与其他 Agent 共用会话。支持批次的同版证据可复用，逐项核实际输入一致。
3. 故障注入仅操作独立测试副本。每次改变一个条件，记录错误阶段、返回值、未启动或未切换的证据、上个良品实际重开和修复后重放。启动失败时区分文件、装载、协议、服务、数据和业务行为。缺条件保留待验。
4. 执行者在本案 §9 折叠关键结果及独立重建方式。归档前核对两台机器的材料目录，按各仓规则收尾。后续依赖的是已采用脚本、锁定来源和批准的版本记录，不能要求保留已归档计划的工作目录。

<a id="transfer"></a>

## 6. X0 · 在 VMware NAT 下交付到指定 Aunix

[设计与切换条件](../design/83-spark-native-linux-and-arm64.md#transfer) · [Lang-1389 实施与命令](../plans/archive/1389-m35-spark-aunix-transfer.md) · [排期](../design/strategy/v06-m35-delivery-roadmap.md#x0)

**按用途选择。** 2026-12-19 起，普通案只在 Spark 运行，需要来宾联调的专项可用下方 C。正式交付保留 B 主用、A 备用。统一工具 `scripts/aunix_transfer.py` 已实现；实际采用提交、已验路线和未获授权项以 [PLAN-1389 §9](../plans/archive/1389-m35-spark-aunix-transfer.md) 为准。1377、1378 原制备路径不变。

**B 的访问边界（2026-12-19 实测）。** B 读取需要环境负责人另行为 Aunix 登记受限只读别名与专用密钥；C 隧道密钥被 forced command 禁止执行远程命令，不能复用。本案临时验证入口已随归档撤销，后续在稳定路径重新登记并核指纹，勿指向已清理的临时助手。B gate 只允许 legacy `scp -f` 源模式读取 Spark 登记 `export/readiness.txt` 与 `export/<安全 build-id>/{transfer.json,payload.tar}`，越界、写与非 scp 命令均拒绝。A relay 与 C 开发不因该入口撤回而失效；SDK 默认直送仍缺写入授权，只保留显式 relay 的有界证据。

<a id="dev-tunnel"></a>

### C · 在 Spark 自主传输和验证（已通）

**当前入口**　从有授权的 Spark 账户直接运行 `ssh -nT aunix 'id -un; uname -m; readlink -f /run/current-system'`。核返回为已登记用户、`x86_64` 及预期系统代际。Windows 只需保持 VMware 和指定来宾运行。使用 SSH 别名，不从 Spark 直连来宾的私网地址。Aunix 的默认非交互 PATH 可能没有 Python，使用经确认的解释器绝对路径。不要换用管理员身份。

| 目的 | 在 Spark 执行 | 通过条件 |
|---|---|---|
| 核配置 | `ssh -G aunix`，再用 `ss -H -lnt 'sport = :22022'` | 用户和主机别名正确，端口只绑定 `127.0.0.1:22022`，严格主机校验生效 |
| 核开发目标 | `ssh -nT aunix 'uname -sm; getconf GNU_LIBC_VERSION; command -v rsync'` | 返回 Linux x86_64、来宾 glibc 和工具。核对登记的实例及系统代际后才能上传 |
| 传输与回收 | 由 Spark 调 `rsync` 或 `scp`，目标为 `aunix:` 下的本轮目录 | 包外固定预期，先验件再运行，取回程序退出、双流、测试结果和摘要。连接失败需分清是否已经执行 |

**单文件开发探针示例（[c02-guide 已实测](../plans/archive/1389-m35-spark-aunix-transfer.md)）。** 在 Spark 的 Bash 会话操作（默认 fish 时先进入 `bash`）。按 §1 设置 `PLAN_NO`、`RUN_ID`、`P`，提前核准并登记来宾的计划根和仓名。`PROBE` 为已核的无参数、单文件 ELF，`EXPECTED_SHA` 从独立构建记录取得，`EXPECTED_RC` 默认为 0。一次一个新轮次，先核上表身份及回环条件。以下不修改受管安装目录。仅用于已核来源的独立样本。需要多个输入文件或 SDK 的应用须按本案清单完整传送并使用原验证器。

```bash
set -euo pipefail
: "${PROBE:?absolute path of a trusted x86-64 probe}"
: "${EXPECTED_SHA:?approved SHA-256}"
: "${EXPECTED_RC:=0}"
: "${REPO_NAME:?auto-lang or auto-ui}"
[[ "$REPO_NAME" == auto-lang || "$REPO_NAME" == auto-ui ]]
[[ "$PLAN_NO" =~ ^[0-9]+$ && "$RUN_ID" =~ ^[a-zA-Z0-9_-]+$ ]]
[[ "$EXPECTED_SHA" =~ ^[a-f0-9]{64}$ && "$EXPECTED_RC" =~ ^[0-9]+$ ]]
[[ "$PROBE" == /* && -f "$PROBE" && ! -L "$PROBE" && -x "$PROBE" ]]
[[ "$(sha256sum < "$PROBE" | cut -d' ' -f1)" == "$EXPECTED_SHA" ]]
LC_ALL=C readelf -h "$PROBE" | grep -F 'Advanced Micro Devices X86-64'
base="plan-artifacts/plan-$PLAN_NO/$REPO_NAME"
job="$base/$RUN_ID"
mkdir -m 700 -- "$P/c-results"
ssh -nT aunix "set -eu; umask 077; test \"\$(uname -m)\" = x86_64; cd '$base'; test \"\$(pwd -P)\" = \"\$HOME/$base\"; mkdir '$RUN_ID'; cd '$RUN_ID'; mkdir incoming results"
rsync -rtpc --itemize-changes -- "$PROBE" "aunix:$job/incoming/probe"
ssh -nT aunix "set -eu; cd '$job'; printf '%s  incoming/probe\\n' '$EXPECTED_SHA' | sha256sum -c -; test ! -e accepted; mv -T incoming accepted"
rc=0
ssh -nT aunix "cd '$job' || exit 125; timeout 30 ./accepted/probe >results/out 2>results/err; r=\$?; printf '%s\\n' \"\$r\" >results/rc; exit \"\$r\"" || rc=$?
scp -q "aunix:$job/results/out" "aunix:$job/results/err" "aunix:$job/results/rc" "$P/c-results/"
[[ "$rc" != 255 && "$rc" == "$(cat "$P/c-results/rc")" && "$rc" == "$EXPECTED_RC" ]]
cat "$P/c-results/out"
cat "$P/c-results/err" >&2
```

最后按该探针的独立预期断言输出和内部测试结果。c02-guide 另核 stdout 为 `linux x86_64 42` 加换行、stderr 为空和返回码 0。退出 255、断线、超时、缺收据或内部失败都不能按成功处理。失败先只读查本轮状态，执行结果未知时不重跑。涉及图形时需另核 Aunix 上相应 Wayland 会话、授权、窗口与真实交互，不从 SSH 返回码推断图形通过。

**运行与维护**　Aunix 的 `m35-spark-tunnel.service` 为已启用的 systemd 用户服务，读取 `~/.ssh/m35_spark.conf`。该用户已启用 linger。连接中断由 SSH 保活检测，进程退出后由 systemd 等约 15 秒重试。原生客户端可通过 `systemctl --user status m35-spark-tunnel.service`、`journalctl --user -u m35-spark-tunnel.service -n 30 --no-pager` 查因。Spark 侧的 `~/.ssh/config` 中 `Host aunix` 指向本机端点。主机身份、来源地址或系统代际变化交环境负责人核对。不得关闭严格校验或放宽为全网监听。

**权限和撤回**　两把专用密钥分别用于来宾维持隧道和 Spark 使用开发账户。前者限制来源、监听和命令，后者限制为来宾回环来源并禁用转发和 PTY。开发密钥仍可执行普通用户权限内的命令，不能用于不可信产物。用户只需暂停时在 Aunix 用 `systemctl --user stop m35-spark-tunnel.service`，恢复用 `start`。永久撤回前确认无在途任务，用 `disable --now` 停用，仅按指纹撤销这两条授权与对应配置，核对是否有其他用户服务依赖 linger。计划归档不撤销共用通道。完整关机再启动后的恢复仍待维护窗口核实。

### 6.0 统一工具入口（X0）

`scripts/aunix_transfer.py` 同时充当本机 CLI 和固定远端辅助入口。每台机器使用本机登记的配置目录，里面放 `profile.json` 和 `identities.json`；不把密钥、令牌、完整 SSH 配置或机器地址写进仓库或包。`profile.json` 为 `schema_version=1`、`plan_id=PLAN-1389`、本机 `node_id`（`windows`/`spark`/`aunix`）、`identity_registry`、可选本机 `ssh_config`、`spark` 与 `targets`。机器块保存已登记的 SSH 别名、身份引用、OS/CPU、远端 profile/解释器/辅助入口和登记根；`spark` 还保存 `inbox_root` 与可选取件探针。`identities.json` 为每个 `identity_ref` 登记主机公钥指纹 `SHA256:...`、OS/CPU，及可选系统代际与实例摘要；缺项、主键重复或现值不符即拒绝。SSH 调用强制严格主机校验、无 agent 转发、无额外转发，远端只执行同一已核字节脚本的 `remote-helper`，结构化参数经 stdin 传入。根路径一律从本机 profile 派生，不取自请求正文。

**在 Windows 调度正式交付（A 中转；B 默认入口见 §6.1）。** 以下尖括号均从本次登记与独立生产记录取得；不要用包内自报摘要代替预期。fixture 的 `--expect-value` 是业务预期，生产方应另行固定。

```powershell
$P = "D:/autostack/plan-artifacts/plan-1389/acceptance"
$profile = "<windows registered profile.json>"
python -B scripts/aunix_transfer.py preflight --profile $profile --target vm-a --route relay
python -B scripts/aunix_transfer.py request --profile $profile --target vm-a `
  --build-id x0-v1 --kind fixture --revision "<40-hex commit>" `
  --manifest-sha256 "<sha256(transfer.json) from producer record>" `
  --run-id b01 --out "$P/b01.json" --payload-machine x86_64 --abi fixture-1 --expect-value 42
python -B scripts/aunix_transfer.py deliver --profile $profile --target vm-a `
  --request "$P/b01.json" --attempt-id b01a --route relay --reason comparison
python -B scripts/aunix_transfer.py status --profile $profile --target vm-a --request "$P/b01.json"
python -B scripts/aunix_transfer.py collect --profile $profile --target vm-a `
  --request "$P/b01.json" --out "$P/collected-b01" --require-result
```

`preflight` 只验证选中的一个来宾和所选路线。`request` 写不可覆盖的 `request.json` 及 `request.json.sha256`（复制到另一台机器时两份一起带）；`--direction aunix-to-spark` 只允许在 Aunix 生产 SDK 候选时使用。`--route pull` 是 B，`--route relay` 是 Windows `scp -3` 中转，且必填 `--reason`；`--route dev-tunnel` 只能用于 Spark 声明的开发请求，不能用于正式交付或 SDK 返程。`collect` 省略 `--out` 时写入请求同目录的 `collected/<target>/<run>/<build>/`。退出码：`0` 成功；`2` 配置/校验/传输错误；`3` 要求结果但业务尚未执行（待验）；`4` 业务失败；`5` 消费者内部失败；`6` 回收结果无法绑定/校验。

**在 Spark 生产与 C 开发通道。** Spark 用本机登记的 Python 解释器执行同一工具；`seal` 先写隐藏暂存，完成后才发布到 `<export_root>/<build_id>`：

```text
python3 -B scripts/tests/aunix_transfer_fixture.py make --version v1 --out "<round>/input-v1"
python3 -B scripts/aunix_transfer.py seal --source "<round>/input-v1" --kind fixture --build-id x0-v1 --revision "<40-hex commit>" --out "<spark export_root>/x0-v1" --payload-machine x86_64 --abi fixture-1
sha256sum "<spark export_root>/x0-v1/transfer.json"
```

`seal` 只接受明确来源目录中的普通文件，拒绝链接、日志/控制文件、重复或大小写冲突路径，及在封装中发生变化的来源。它同时写 `payload.tar` 与逐件摘要清单 `transfer.json`；清单不含自身摘要，`manifest_sha256` 就是 `sha256sum transfer.json` 的文件字节摘要。文件表路径为排序后的相对 POSIX 路径，执行位由清单单独固定。把清单摘要单独交给调度方，再由调度方执行 `request`。

C 的所有命令仍由 Spark 通过既有 `aunix` 别名调用；开发请求必须带 `--route dev-tunnel`，不得拿它的路径或收据签正式交付：

```text
python3 -B scripts/aunix_transfer.py preflight --profile "<spark profile>" --target vm-a --route dev-tunnel
python3 -B scripts/aunix_transfer.py request --profile "<spark profile>" --target vm-a --build-id x0-v1 --kind fixture --revision "<40-hex commit>" --manifest-sha256 "<manifest>" --run-id c01 --out "<spark round>/request.json" --payload-machine x86_64 --abi fixture-1 --expect-value 42 --route dev-tunnel
python3 -B scripts/aunix_transfer.py deliver --profile "<spark profile>" --target vm-a --request "<spark round>/request.json" --attempt-id c01a --route dev-tunnel
python3 -B scripts/aunix_transfer.py status --profile "<spark profile>" --target vm-a --request "<spark round>/request.json" --route dev-tunnel
python3 -B scripts/aunix_transfer.py collect --profile "<spark profile>" --target vm-a --request "<spark round>/request.json" --route dev-tunnel --out "<spark round>/collected" --require-result
```

`preflight --route dev-tunnel` 还核 Spark 本机架构、回环解析结果和 `ss` 的 `127.0.0.1:22022` 监听，并核实际来宾身份。收件布局：来宾为 `<target.scope>/<target_id>/<run_id>/{incoming/<attempt_id>,accepted/<build_id>/{payload,receipt.json},results/<build_id>}`；Spark 收件为 `<spark.inbox_root>/<target_id>/<run_id>/...`。接收器先独占暂存，完整校验后再原子提交，收据含请求摘要、身份、清单/归档摘要、尝试、路线与时间；R01 的收据与结果留在包外。`status` 只读，区分未收到、部分/已暂存未提交、拒绝、已提交未运行和业务通过/失败/内部失败；`collect` 只收回收据和允许的 `result.json`、`stdout.txt`、`stderr.txt`，不为回收重跑消费者。fixture 的消费者由 Aunix 上的 `scripts/tests/aunix_transfer_fixture.py consume --input <accepted>/payload --expect <value> --out <round>/results/<build_id>` 运行，结果必须绑定请求与收据摘要。

**SDK 反向。** Aunix 用 `--direction aunix-to-spark --kind sdk-fixture` 生成请求并交出请求原始字节及 sidecar；Windows 用 `return-sdk --route relay --reason <...>` 可以将已批准候选从 Aunix 中转给 Spark 收件区，也可用默认 `--route direct` 由 Aunix 发送。接收机为 ARM64 Spark 时，运输主机的架构不替代 `payload_machine=x86_64` 及清单 ABI；X2 仍独立验收库代际、头库来源、导入与链接。直送权限未获批准时必须以写的 `--reason` 走已批准中转，不得由开发通道代签。

### 6.1 正式交付 B/A 在哪台机器执行

默认一个里程碑集中一次。可先在 Spark 完整交叉构建、封包，另存可信摘要。Windows 开机后再核来宾身份并传件。已有 B/A 都需要传输时两端可达及有效授权，历史演练的临时读取许可不可复用。确认收件和本地输入齐全后再安排来宾桌面，无需让编译作业等待窗口。材料按所属迁移案登记，不能依赖已清理的来源案临时文件。

| 顺序 | 在哪台机器操作 | 看什么才可以继续 |
|---|---|---|
| 1 | Windows 选择逻辑目标和本案根 | 宿主登记的来宾标识、实际来宾、系统代际和 CPU 对得上。旧租约不能当身份依据。多个来宾逐台建请求 |
| 2 | Spark 执行 `seal` | 已冻结修订、版本号、候选文件集合和原发布依据。另将清单摘要交调度方，取件目录在本案获准范围内 |
| 3 | Windows 执行 `preflight` 和 `request` | Windows 能访问指定两端，取得独立预期。B 还需要 Aunix 以自己的获准身份读取本次 Spark 小样本 |
| 4 | Windows 执行 `deliver`，目标机负责核验 | 默认 B 由来宾取件。明确改走 A 时 Windows 用 `scp -3` 中转。两路都须核对目标机收据和原业务清单 |
| 5 | Aunix 上的实际消费者 | 先验收件再用批准的本机入口。按 §1 设置本轮根，消费结果在包外。X3/X4 真实图形消费、服务和恢复交 W3b |
| 6 | Windows 执行 `status` 与 `collect` | 收据、本轮、版本和来宾一致。需要业务验收时检查真实退出与报告。不能因 SSH 成功就登记通过 |

### 6.2 正式交接单

同一构建可以给多个目标，每个目标、每次独立对照都用新的轮次。示例为调度方传给下一位执行者的字段说明，尖括号标记实际取值，禁止把占位值交给收件端。详细命令见 [1389 §6](../plans/archive/1389-m35-spark-aunix-transfer.md)。

| 字段 | 示例或来源 |
|---|---|
| 计划、类型和方向 | `1389`、`fixture`、`spark-to-aunix`。X2 反向使用 `aunix-to-spark` |
| 构建号与输入 | `x0-v1`、生产者完整提交、目标架构和 ABI、清单 SHA-256、业务发布预期 |
| 目标、轮次、尝试 | `<来宾逻辑 ID>`、`b01`、`b01a`。同一轮已确认可重试时换尝试号，另行对照 A 用 `a01` |
| 传输记录 | `pull` 或 `relay`、实际发起机、失败后换路原因、长度、耗时和终态 |
| 回收记录 | 目标收据摘要、实际消费入口和退出、报告摘要、失败或未执行原因、旧版本核对和剩余材料 |

**正式换路规则**　直连未配置或已确认网络不可达时，保留 B 结果，核实目标尚未提交，再明确选择 A。不得把主机身份变化、认证或授权失败、摘要不符、错误平台或业务错误当作网络问题。状态不清先查 `status`，只缺结果先重试 `collect`。B、A 的比较必须确认两边实际发生了传输。

**SDK 反向**　Aunix 只交 X2 确认的来源文件与材料。Spark 收件区的写权限需单独核实。未配置直送且已经批准中转时可从 Windows 反向中转。接收后 X2 再核摘要、代际、匹配的头库和链接。不得因收件主机为 ARM64 改写库的 x86-64 目标。

**清理**　Windows、Spark、Aunix 的实际暂存位置分别登记。失败时保留本轮诊断和上次可用版本，归档时按所属计划折叠摘要和核对释放。不得把其他计划即将清理的临时目录写进长期配置。

<a id="batch2"></a>

## 7. 第二批四案的接手顺序

[按机器分派](../design/strategy/v06-m35-delivery-roadmap.md#dispatch) · [正式计划入口](../design/strategy/v06-m35-delivery-roadmap.md#batch2)

1. **先在各自实施机核实际版本。** Windows 和 Spark 的工作树可能不同步，先核已采用提交、计划号、修订、归档位置、在途分支和未提交变更。不要用较早的 drafting 文件覆盖归档或执行记录。若同一计划两端有调整，保留已有任务与实测，按内容核未覆盖项。可用 `git log -1 --oneline`、`git status --short`、`git log --oneline --all -- docs/plans/` 追踪来源。
2. **语言仓前置。** 远端 `2f8369116f` 中已归档 1379～1384。按需读取 `docs/reports/plan-1382.md`、`plan-1383.md`、`plan-1384.md` 与实际代码。该版本已有 `ace-spark-platform-io`、`ace-spark-av`、`ace-spark-a2r`、`ace-spark-stdlib`，只复用相关子集。先在采用树核真实组名，若 Windows 这边尚未同步，不应从旧树推断 Spark 缺实现。

   1382 以 [Spark 归档](../plans/archive/1382-m35-arm64-av-platform-io.md)和[交付报告](../reports/plan-1382.md)为准。Windows 的 r2 草案早于归档，后续复验可对照其关注的非零业务返回、释放后访问、超时后邻进程存活、回环双向收发和 x86 目标号表隔离。逐项查实测范围，未覆盖的项目不计为通过，无需重开 1382。

3. **UI 开发配置。** UI-263 已归档，复用已验证的 `linux-x11` 与纯 Wayland 隔离配置。UI-272 已交付独立窗和 RQHost，UI-271 复用已采用的入口。窗口类测试按可用的真实桌面安排。
4. **按入口调度。** 沿用 UI-272 的独立宿主启动和清理方法，UI-271 先交包目标、只读验包与独立窗，RQ 试验按窗口串行。1385 已交目标定义，1390 已验 ARM64 对象。1391 已验最小链接与启动。每个共享文件由路线表中的主写者先交冻结提交。
5. **分别交证据。** UI 记录实际源码、事件处理者、后端、协议、进程和窗口状态。AC 记录源码、受检入口、目标、对象、镜像、执行环境与原始输出。每次增加固定组或改变图形并发，按 1380 的测量边界交 S5c 复核，避免在性能测量时并发重载。

<a id="d-work"></a>

## 8. Spark First · D 线交接和本机定向回归

先读 [W 线](../design/strategy/v06-m35-delivery-roadmap.md#w-route)与 [Design 83](../design/83-spark-native-linux-and-arm64.md#windows-acceptance)。§8.1 选择主机和验证窗口，§8.2、8.3 保留 D0 已冻结的定向请求协议和样例。§9 是普通计划默认的 Git 交接。D6 是可选的 Windows 本地执行工具，不能替代 W1～W4，也不要求普通 Spark 计划逐案生成 D6 请求。

1. **确认版本。** 计划与进度看各仓主检出。Spark 上阅读 `~/autostack/auto-lang/docs/guides/m35-spark-execution.md`，旧实施树可能不含新文档。核 `git status -sb`、`git rev-parse HEAD`、依赖与锁。缺提交先交接，不重置在途分支。按 §1 初始化单案登记目录和全新轮次，输出只进本案材料区。严禁以共享 target 或文件链接跨仓顶替真实依赖。
2. **申明分工。** 写主办机、代码提交、提交所含依赖、当前工具链、实际构建宿主、目标 ABI、实际执行机、桌面协议、固定组或用例、独立预期、Windows 接手点、负责人、回退版本。只在一处实施，W 负责人在本期冻结候选复验，原提交可用于诊断。若不同提交包含纯簿记差异须给出差异及输入等价依据。
3. **选择测试。** 在语言专树运行 `python3 -B scripts/fixed-tests.py --list`、`python3 -B scripts/fixed-tests.py ace-syntax --select-only`。Windows 使用 `python -B`。这是静态导航。实际验证按各案指定的 `cargo t` 组跑。核执行数、内部结果、首次红、重放、平台排除、准备与运行时间、资源和清理。UI 用 UI 仓入口。严禁用 zero tests、ignored、NOT_APPLICABLE、只编译或选中来替代业务结果。
4. **需要 D0 定向请求时。** D0 的最小样单为 `m35-win-request/1`，回执为 `m35-win-result/1`。请求绑定 `request_id / plan_id / repo / revision / inputs_sha256 / groups / expected / target / reason`，外加独立保存的请求字节 SHA-256。回执绑定 `request_id / request_sha256 / revision / host / target / groups / counts / status / exit_code / evidence_sha256`。声明未执行时退出码为空并记录原因。逐组区分通过、失败、未执行与环境阻塞。D0 核定字段解释后按版本交接。首个工具仅接批准的语言仓 Windows 固定组，UI、原生专项及其他仓走各自人工入口。
5. **送达与恢复。** 普通兼容性走 §9。必要的定向请求按已批准渠道交本机负责人。Windows 主动在空闲时段核身份、复核范围并执行，禁止把请求当脚本。返回结果后 Spark 对照原请求、主机和实际用例。没有 Windows 证据时保留待验，不妨碍独立实现。C 只访问 Aunix，见[开发通道](#dev-tunnel)。Windows 不跑 Linux/WSL。无自动开端口、上传密钥、切换默认目标或触发全仓回归。
6. **阶段记录。** 采用按职责生效。把同版成功集、未迁项、验证机、结果与重验触发写入计划 §9。S5c/D7 复用工作负载身份一致的结果，成本按首次、增量、热测和端到端分别记录。归档前折叠必要摘要，再按各机登记及守卫规则清理。

### 8.1 可复制任务分派模板与五类场景（按 Design 83 §1.1 实填）

复制下表登记。主办为非 Spark 时写明原因和迁回条件。最晚回签时点默认是**本里程碑两端签收前（M3.5 为 W4 前）**。早验是优先排队，真正以 Windows 为交付前置的例外须按 §9 写清依赖的具体步骤。UI 按 W3a 本机与 W3b 来宾分交，不能仅凭固定组名转交语言仓。

| 仓 | 计划 | 主办 | 验证方 | 源码提交 | 依赖锁 (`Cargo.lock` SHA-256) | host / target / 执行机 | 窗口 | 受影响接口 | 最晚回签时点 | 证据位置 | 回退版本 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `<repo>` | `PLAN-<NNN>` | `<Spark \| Windows \| 双端>` | `<对端>` | `<40位提交>` | `<64位摘要>` | `<build_host> / <target_triple> / <exec_host>` | `<独占/常规时段>` | `<模块/接口>` | `<本期 W4 前或具体例外>` | `plan-artifacts/plan-<NNN>/<repo>/` | `<上一良品提交>` |

五类基准场景（与 V-01 对应，完整 12 列 + 例外/迁回列；开工时将尖括号占位替换为实值）：

| 场景 | 仓 | 计划 | 主办 | 验证方 | 源码提交 | 依赖锁 (`Cargo.lock` SHA-256) | host / target / 执行机 | 窗口 | 受影响接口 | 最晚回签时点 | 证据位置 | 回退版本 | 例外原因 / 迁回条件（非 Spark 主办必填） |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1. 纯词法算法 | `auto-lang` | `PLAN-1394`（示例） | Spark | Windows | `<40位提交>` | `<64位Cargo.lock摘要>` | `aarch64-unknown-linux-gnu` / `aarch64-unknown-linux-gnu` & `x86_64-pc-windows-msvc` / Spark 日常，冻结后交 Windows | 常规低负载窗口 | `crates/syntax-runtime/src/lexer/` | W1 在本期候选上验 ace-syntax | `plan-artifacts/plan-<NNN>/auto-lang/` | `<上一良品提交>` | Spark 默认主办，无例外 |
| 2. 共享 MIR 修改 | `auto-lang` | `PLAN-1394` / `1385`（示例） | Spark | Windows（+ Aunix 按需） | `<40位提交>` | `<64位Cargo.lock摘要>` | `aarch64-unknown-linux-gnu` / 各消费目标 / Spark + Windows 原消费者 | 本期候选窗口 | MIR、AV、A2R、直接 AC、LSP/UI 调用端 | Spark 每阶段核本机消费者。两端在本期迁移案核受影响入口，格式变化可早验 | `plan-artifacts/plan-<NNN>/auto-lang/` | `<上一良品提交>` | Spark 默认主办，无例外 |
| 3. Win32 DLL 开发 | `auto-lang` | Win32 provider 案（示例） | Windows | Spark（改跨平台绑定时） | `<40位提交>` | `<64位Cargo.lock摘要>` | `x86_64-pc-windows-msvc` / `x86_64-pc-windows-msvc` / Windows | Windows MSVC 空闲窗口 | Win32 DLL、跨平台绑定 | 同一提交若修改跨平台绑定，同步补 Spark 侧证据 | `plan-artifacts/plan-<NNN>/auto-lang/` | `<上一良品提交>` | 例外：依赖 Win32 API、MSVC、PE/COFF DLL 装载，Linux/Spark 无法原生执行。迁回：恢复跨平台通用接口并提供 Linux 实现后迁回通用层 |
| 4. FFI 布局与回调 | `auto-lang` | M3.5 S4a/b/c（示例） | Spark | Windows + Spark（承诺 Linux x86-64 时加 Aunix） | `<40位提交>` | `<64位Cargo.lock摘要>` | ARM64 AAPCS64 与 Win64 MSVC 并排（SysV x86-64 另验 Aunix） | 高风险首样可早验 | AAPCS64、Win64 ABI、SysV x86-64 ABI、回调 | Spark 本机实跑。Win64 交 W2，SysV 实跑交 OS-102 | `plan-artifacts/plan-<NNN>/auto-lang/` | `<上一良品提交>` | 例外：AAPCS64、Win64 与 SysV x86-64 ABI/布局互不认证。迁回：仅纯算法层可由 Spark 单独推进，ABI 布局恒需多端并排取证 |
| 5. 组件主题与 IME / 剪贴板 | `auto-ui` | `UI-275`（示例） | Spark | Windows + Aunix Wayland（触及 IME/剪贴板时） | `<40位提交>` | `<64位Cargo.lock摘要>` | Spark 先验 X11 及已支持的 Weston 路径。两端系统集成交集中验收 | 桌面窗口独占时段 | `auto-ui` 主题、IME、剪贴板 | W3a/b 分别复验，系统边界变化可提前预约真机 | `plan-artifacts/plan-<NNN>/auto-ui/` | `<上一良品提交>` | Spark 默认主办通用组件；真实 IME/剪贴板按目标平台预约验收 |

### 8.2 版本化请求与回执规约（D0 冻结字段，供 D1 / D6 消费）

所有交接文件均为 **UTF-8 JSON 对象**，解析器必须**拒绝重复键**、**未知字段**及任何未声明的命令/执行/凭据/绝对路径字段（如 `command`、`cmd`、`shell`、`argv`、`args`、`script`、`exec`、`executable`、`env`、`cwd`、`url`、`remote`、`path`、`token`、`secret`、`private_key`、`username` 等）。

1. **输入清单 `m35-input-manifest/1`**（计算跨 OS 确定性 `inputs_sha256`）：
   - 顶层必填字段（无 OS 相关字段）：`schema`、`repo`、`revision`（40 位完整提交）、`hash_source`（固定 `"git-blob-raw-bytes"`）、`eol_policy`（固定 `"git-cat-file-blob-no-normalization; .gitattributes pinned in files[]"`）、`file_count`、`files`。
   - `files` 按仓内 POSIX 相对路径升序唯一排列，至少包含 `.cargo/config.toml`、`.config/nextest-full.toml`、`.gitattributes`、`Cargo.lock`、`scripts/fixed-tests.py`、`scripts/test-governance/toolchains.json`、`scripts/test-groups.toml` 及受测组全部源码/夹具/预期文件（`ace-syntax` 为 `crates/syntax-{artifacts,core,grammar,runtime}/` 全部跟踪文件）。
   - 每项**仅**包含 `{ path, sha256, size }`，均来自 `git cat-file blob <revision>:<path>` 原始字节（**禁止**把工作树行尾属性或 `worktree_matches_blob` 写入清单正文，以免 Windows `core.autocrlf` 导致两端 `inputs_sha256` 漂移）。本地工作树干净与行尾差异检查单独写入本机诊断文件 `worktree-check.json`。
   - `inputs_sha256` = 规范化 JSON 清单文件（UTF-8、LF、`sort_keys=True`、`indent=2`、末尾换行）的**原始字节** SHA-256，必须由独立交接渠道传递，禁止用包内自报值自证。

2. **执行请求 `m35-win-request/1`**（`request.json`，另附独立 `request.json.sha256`）：
   - `schema`: `"m35-win-request/1"`
   - `request_id`: 只含 `[A-Za-z0-9_-]` 的计划号+唯一轮次（如 `"1392-r01"`）
   - `plan_id`: `"PLAN-<NNN>"`；`repo`: `"auto-lang"`；`revision`: 40 位完整提交；`inputs_sha256`: 64 位小写 hex
   - `groups`: 唯一原 TOML 组名非空数组（首轮单组 `["ace-syntax"]`；拒绝 `all`、`ace`、`ace-linux`、`ace-perf`、`ace-spark-*` 及 `-` 开头参数）
   - `expected`: `{ config_sha256, per_group: { "<group>": { runner, domain, workspace, config_file, expression, tools, min_executed, expected_test_count, expected_test_set_sha256, allowed_exclusions, require_gate_passed: true, allow_zero_executed: false } } }`；`per_group` 的键集合必须与 `groups` 严格相等（不得写“进程退出 0 即可”）
   - `test_set_sha256` 规范公式（**D0 冻结，跨平台统一**）：取 `results.json` 中 `results[i]["selected"]` 去重后的 `(str(item["binary"]), str(item["test"]))` 集合，逐项格式化为 `f"{binary}::{test}"`，按 Unicode/UTF-8 码点升序排列，每项后接 LF（`\n`，含末尾换行），对 UTF-8 字节计算小写 SHA-256（即 `"".join(f"{s}\n" for s in sorted({f"{x['binary']}::{x['test']}" for x in selected}))`）。
   - `request.json` 传递要求：通过获准渠道同时交付 `request.json` **原始字节**与独立记录的 `request_sha256`；若对端未收到原件而按规约重建，须如实绑定其实际核准的 `request_sha256`，**禁止**盲抄未核验摘要。
   - `target`: `"x86_64-pc-windows-msvc"`；`reason`: 非空原因说明（仅说明用途，非命令）
   - `attempt`: 正整数（首轮 `1`）；`retry_of`: `attempt == 1` 时为 `null`，重试时填上一轮 `request_id`

3. **执行回执 `m35-win-result/1`**（`result.json`）：
   - `schema`: `"m35-win-result/1"`
   - 绑定字段：`request_id`、`request_sha256`（由接收方独立核准的请求原始字节 SHA-256）、`plan_id`、`repo`、`revision`、`inputs_sha256`、`target`、`groups`
   - `host`: `{ rustc_host, os, arch, ... }`，其中 `rustc_host` 必须等于 `target`（且不得等于 Spark 宿主 `aarch64-unknown-linux-gnu`）
   - `counts`: 按请求组逐组映射 `{ selected, discovered, executed, passed, failed, skipped, not_run, excluded }`
   - `checks`: `{ config_sha256, gate_passed, invocations: [{ groups, outcome, executed, test_set_sha256, group_test_map? }], wall_seconds? }`；**混合 invocation 无法逐组还原时必须提供 `group_test_map`**；首轮单组 `ace-syntax`
   - `status`: 仅取 `PASS` | `FAIL` | `BLOCKED` | `NOT_RUN`
   - `exit_code`: `PASS` 必须为 `0`；`NOT_RUN` 或未启动的 `BLOCKED` 必须为 `null`
   - `evidence_sha256`: `PASS` 必填原始 `results.json` 文件 SHA-256；`reason`: 非 `PASS` 时必填原因
   - 重试链：`attempt > 1` 必须带 `retry_of` 与非空 `previous_attempts`（保留首败 `request_id`、`attempt`、`status`、`exit_code`、`reason`）

4. **拒收规则**（任何一项命中均不得签 `PASS`）：同 `request_id` 异内容（`request_sha256` 不符）、错提交、错组名/`expected.per_group` 键不匹配/多组未映射、清单夹带 OS 相关字段、缺 `results.json` 报告或 `--select-only` 充当执行结果、零执行（`executed == 0`）、计数不一致（`executed != passed` 或 `failed/not_run/skipped > 0`）、重复键、未声明命令字段、`NOT_RUN` 带 `exit_code: 0`、重试缺失 `previous_attempts`、绝对路径或秘密信息泄漏。

**与 D1 / D6 的字段冻结关系**：`PLAN-1393`（D1）与 `PLAN-1396`（D6）须直接复用上述 `schema` 与字段语义，不得私设同名异义字段；D6 工具 `scripts/m35_windows_regression.py` 交付前，人工流程严格使用同一格式。

### 8.3 脱敏样例、双端重建步骤与无工具人工接力

以下为**脱敏结构样例**（不含任何本地绝对路径、账号、主机地址或秘密；占位摘要须由实跑生成，**禁止**把示例或本地模拟当成真实 Windows 回签）：

```json
{
  "attempt": 1,
  "expected": {
    "config_sha256": "<64-hex-test-groups-toml-sha256>",
    "per_group": {
      "ace-syntax": {
        "allow_zero_executed": false,
        "allowed_exclusions": [
          "performance::",
          "linux::",
          "tests::aavm2_t3::test_aavm2_t3_tower_milestone"
        ],
        "config_file": ".config/nextest-full.toml",
        "domain": "ace",
        "expected_test_count": 175,
        "expected_test_set_sha256": "<64-hex-sorted-binary-test-sha256>",
        "expression": "((((all()) and not test(/(^|::)performance::/))) and not test(/(^|::)linux::/)) and not test(=tests::aavm2_t3::test_aavm2_t3_tower_milestone)",
        "min_executed": 1,
        "require_gate_passed": true,
        "runner": "nextest",
        "tools": [],
        "workspace": "."
      }
    }
  },
  "groups": ["ace-syntax"],
  "inputs_sha256": "<64-hex-manifest-sha256>",
  "plan_id": "PLAN-1392",
  "reason": "M3.5 D0 cross-host ace-syntax roundtrip signoff",
  "repo": "auto-lang",
  "request_id": "1392-r01",
  "retry_of": null,
  "revision": "<40-hex-full-commit-sha>",
  "schema": "m35-win-request/1",
  "target": "x86_64-pc-windows-msvc"
}
```

```json
{
  "attempt": 1,
  "checks": {
    "config_sha256": "<64-hex-test-groups-toml-sha256>",
    "gate_passed": true,
    "invocations": [
      {
        "executed": 175,
        "groups": ["ace-syntax"],
        "outcome": "PASS",
        "test_set_sha256": "<64-hex-sorted-binary-test-sha256>"
      }
    ],
    "wall_seconds": 0.0
  },
  "counts": {
    "ace-syntax": {
      "discovered": 175,
      "excluded": 0,
      "executed": 175,
      "failed": 0,
      "not_run": 0,
      "passed": 175,
      "selected": 175,
      "skipped": 0
    }
  },
  "evidence_sha256": "<64-hex-windows-results-json-sha256>",
  "exit_code": 0,
  "groups": ["ace-syntax"],
  "host": {
    "arch": "x86_64",
    "os": "Windows",
    "rustc_host": "x86_64-pc-windows-msvc"
  },
  "inputs_sha256": "<64-hex-manifest-sha256>",
  "plan_id": "PLAN-1392",
  "reason": "Sanitized schema example only",
  "repo": "auto-lang",
  "request_id": "1392-r01",
  "request_sha256": "<64-hex-request-json-sha256>",
  "retry_of": null,
  "revision": "<40-hex-full-commit-sha>",
  "schema": "m35-win-result/1",
  "status": "PASS",
  "target": "x86_64-pc-windows-msvc"
}
```

**独立重建 `input-manifest.json`（Python 3 标准库，双端跨 OS 逐字节一致）**：

```python
import hashlib, json, subprocess, sys
from pathlib import Path

rev, out_path = sys.argv[1], Path(sys.argv[2])
paths = {
    ".cargo/config.toml", ".config/nextest-full.toml", ".gitattributes",
    "Cargo.lock", "scripts/fixed-tests.py",
    "scripts/test-governance/toolchains.json", "scripts/test-groups.toml",
}
for d in (
    "crates/syntax-artifacts", "crates/syntax-core",
    "crates/syntax-grammar", "crates/syntax-runtime",
):
    out = subprocess.check_output(["git", "ls-tree", "-r", "--name-only", rev, d]).decode("utf-8")
    paths.update(p.strip() for p in out.splitlines() if p.strip())
files = []
for rel in sorted(paths):
    blob = subprocess.check_output(["git", "cat-file", "blob", f"{rev}:{rel}"])
    files.append({"path": rel, "sha256": hashlib.sha256(blob).hexdigest(), "size": len(blob)})
doc = {
    "eol_policy": "git-cat-file-blob-no-normalization; .gitattributes pinned in files[]",
    "file_count": len(files),
    "files": files,
    "hash_source": "git-blob-raw-bytes",
    "repo": "auto-lang",
    "revision": rev,
    "schema": "m35-input-manifest/1",
}
raw = (json.dumps(doc, ensure_ascii=False, indent=2, sort_keys=True) + "\n").encode("utf-8")
out_path.write_bytes(raw)
print(hashlib.sha256(raw).hexdigest())
```

**独立计算 `test_set_sha256`（Python 3 标准库，与上文 §8.2 冻结公式一致）**：

```python
import hashlib, json, sys
from pathlib import Path

doc = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
ids = sorted({
    f"{item['binary']}::{item['test']}"
    for inv in doc["results"]
    for item in inv["selected"]
})
payload = "".join(f"{s}\n" for s in ids).encode("utf-8")
print(hashlib.sha256(payload).hexdigest())
```

**需要定向实跑时的双端重建样例**　以下针对 D0 的 ace-syntax，供已确认需要此流程的 Windows 本地验证使用。其他组按实际授权和本仓入口处理，UI、Native 和发布不套用该样例。

1. **Spark 端（原生 Bash）**：在干净专树根初始化 `$P` 后，核身份、生成清单、静态选择并运行真实 `ace-syntax`（`domain = "ace"` 须先 `--prepare-only`）：
   ```bash
   git rev-parse HEAD && git status --porcelain && rustc -vV
   python3 -B scripts/fixed-tests.py ace-syntax --select-only > "$P/select.json"
   cargo t ace-syntax --prepare-only --out "$P/spark-prep"
   cargo t ace-syntax --run-prepared "$P/spark-prep/prepared.json" --out "$P/spark-syntax"
   sha256sum "$P/handoff/input-manifest.json" "$P/handoff/request.json" "$P/spark-syntax/results.json"
   ```
   经获准文件渠道将脱敏 `input-manifest.json`、`request.json` 以及**独立记录的** `inputs_sha256`、`request_sha256`、`revision` 交给 Windows 负责人。

2. **Windows 端（PowerShell 7，禁止跑 Linux/WSL 用例）**：在已有干净验证树核同一 `<40-hex-full-commit-sha>`，先独立重建 `input-manifest.json` 并用 `Get-FileHash` 核准原始文件字节，再准备并执行单组 `ace-syntax`：
   ```powershell
   git rev-parse HEAD
   git status --porcelain
   rustc -vV
   Get-FileHash -Algorithm SHA256 "$P/handoff/input-manifest.json", "$P/handoff/request.json"
   python -B scripts/fixed-tests.py ace-syntax --select-only > "$P/select.json"
   cargo t ace-syntax --prepare-only --out "$P/win-prep"
   if ($LASTEXITCODE -ne 0) { throw "prepare failed: $LASTEXITCODE" }
   cargo t ace-syntax --run-prepared "$P/win-prep/prepared.json" --out "$P/win-syntax"
   $winRc = $LASTEXITCODE
   "$winRc" | Set-Content "$P/win-syntax.rc"
   Get-FileHash -Algorithm SHA256 "$P/win-syntax/results.json"
   ```
   按 `$P/win-syntax/results.json` 逐项填写 `m35-win-result/1`（核 `gate_passed`、`selected_groups`、`executed`、`passed`、`failed`、`skipped`、`not_run`、`excluded` 及 `test_set_sha256`），随 `results.json` 回传 Spark。若 Windows 当前未执行，返回 `status: "NOT_RUN"`、`exit_code: null` 及原因；若环境或身份阻塞，返回 `status: "BLOCKED"`、`exit_code: null` 及原因。

3. **回退与边界**：Windows 负责人未回签真实 `result.json` 与 `results.json` 前，相关跨机验证项必须保留待验，不得以 Spark 本地模拟或 `--select-only` 替代。若需回退，恢复前一已验提交与原 `cargo t <group>` 人工入口。 这里的待验只限制 Windows 结论，不能据此暂停普通 Spark 案。

<a id="w-handoff"></a>

**2026-12-24 · 使用范围。** M3.5 按本节原分工。AACE 的 M4～M8 只在 Spark 本机开发、复审与签收，模板只用于登记平台影响，不逐案发包或回签。M8.5 按[分站清单](../design/strategy/v06-m4-m13-platforms.md#m85)执行，在 B 通过后集中交 Windows。C 与 D 顺序进行，E 再统一签收。逐期两案规则仅续用于 M9～M13。

## 9. Spark 来源计划与里程碑双端交接

**2026-12-24 交接**　OS-105、首轮五案、[1445](../reports/plan-1445.md) 与 [OS-112](../../../auto-os/docs/reports/plan-112.md) 已归档。按[版本表](../design/strategy/v06-m3-m35-execution.md#baseline)核实测版与组合版本。Spark 在 [OS-113](../../../auto-os/docs/plans/113-m35-spark-final-repairs-and-revalidation.md) T-01 固定 [Explorer 实测树](../design/strategy/v06-m3-m35-execution.md#explorer-freeze)，T-02～04 可并行，T-07 交 Linux/ARM64 和 KVM/QEMU Aunix/ARM64 的[未决业务及复验依据](../design/strategy/v06-m3-m35-execution.md#spark)，Win 收件后对照已归档的 [1420 四环境签收报告](../reports/plan-1420.md) 复核 Windows/x86-64 与 Aunix/x86-64 差额。按[分平台交接表](../design/strategy/v06-m3-m35-execution.md#handoff)记录系统、架构、会话、加速及加载件。OS-105 的 146 行保留原判，非首发 89 行移交 M8 完成后。

**不需要从 Spark SSH 到 Windows。** 入口是各仓原计划 §9 随正常 Git 交付的文字记录。旧版计划没有 §9 时写在原有复审记录中，例如 Parser-015 的 §6。兼容旧“Windows 集中验收交接”和新“里程碑双端交接”标题，注明所在章节。Windows 侧读取本期已采用版本，独立选择和执行测试。Spark 不在 Windows 创建文件，不必等待在线接收人，也不依赖 C 通道、D6 自动化或临时目录。C 只用于指定 Aunix。

**本轮接手**　先核 [当前分派](../design/strategy/v06-m35-delivery-roadmap.md#dispatch) 与各仓采用版本。1390 已交付 [ARM64 对象](../reports/plan-1390.md)，1391 已交付 [ARM64 启动与 ELF](../reports/plan-1391.md)，后续在各自材料目录按归档 §6 复建。UI-275 已归档，见 [D5 实测报告](../../../auto-ui/docs/reports/plan-275.md)。按证据范围交 W3a/b，UI-277 直接开展四格、双实例和失联恢复。按需使用 [UI-279 的嵌套 Weston 操作指南](../../../auto-ui/docs/guides/spark-weston.md)，单独登记 Wayland 验证。不要依赖旧临时探针。

| 实际执行位置 | 来源案在 Spark 做什么 | 平台接收方 |
|---|---|---|
| Spark ARM64 | 适用组、真实业务、负控、回退。按入口分列 X11、[L1 嵌套 Weston 和 L2 来宾](../design/strategy/v06-m35-delivery-roadmap.md#local-linux) | 交同源输入及独立预期，本机结果不外推 |
| Aunix x86-64 非图形 | 交重建命令、期望、目标依赖和风险。普通案不连 VM | Mx-A 集中验收件、ELF、依赖、命令、失败路径、ABI 和恢复。M3.5 由 OS-102 领取 |
| Windows 原生 | 提供输入及预期，无须连 Windows | [W3a · UI-278](../design/strategy/v06-m35-delivery-roadmap.md#w3a) 核本机 DPI、窗口、环境及安装 |
| Aunix x86-64 Wayland | 标明待验，给出控件、事件、启动与恢复步骤 | [W3b · OS-102](../design/strategy/v06-m35-delivery-roadmap.md#w3b) 由 Windows 侧在 VMware 控制台内操作，记录协议、进程、业务值和恢复 |

锁屏或无图形会话时不尝试登录、注入显示变量或变更认证。SSH 成功不能填入 GUI。OS-100 的 H3 和非图形实测按原案交付，H4 归 OS-102。已证实会影响交付的真实故障先处理。1397 的两份制备与目标命令行对照不能转交为图形待验。

### 9.1 Spark 在 work、review、merge 各做什么

1. **work**　核仓和真实消费者。只执行本机职责，在 §9 登记 Windows 与 Aunix x64 的影响、样本及回退。未涉及的平台给出调用或构建依据。W1、W2、W3a、W3b 仅为 M3.5 的分工。
2. **review**　逐条检查承诺、真实结果、反例、受影响消费者和可重建输入，检查有没有把 Windows 生产依赖藏在待验里。普通项只要求交接完整。对明确需要双端样本、Win32 实现或已有实锤回归的条目，列责任人、阻塞的 AC/步骤和解除条件。
3. **merge**　记录实际代码提交与采用关系，若合入或变基改变输入则更新来源和差额。归档前把必要样本、重建步骤、测试选择、回退方法写入可持久读取的位置。§9 的交接可与正常归档一起入库，无需等接收方改回原计划。未迁用例、失败和跳过保留原分类。

### 9.2 复制到来源计划 §9 的模板

每个实际检查一行。内容可写成列表或表格，无需新建全仓数据库。下面是说明性占位，签收前替换成实际值。只交换脱敏信息，路径使用仓内相对路径。

```text
里程碑双端交接
milestone = M3.5
source = <仓>/<计划文件名>@r<修订> / <AC 或接口>
item = <唯一检查名>    owner = <Mx-W 或 Mx-A，M3.5 写分工和接收计划>
revision = <来源代码完整 SHA>    adopted = <采用提交或可复核的映射>
inputs = <相关仓提交、锁/配置/夹具摘要、输入清单或可重建命令>
impact = <变更入口、消费者、目标、平台专属边界>
linux = <Spark ARM64 真实结果、负控、首败与重放，注明 X11 / 嵌套 Weston / ARM64 来宾>
target = <Windows-native / Aunix-x64-CLI / Aunix-x64-Wayland，分行写>
checks = <命令或操作、工具、独立预期、负控、已知排除、隔离数据和回退>
package = <来宾候选、外部清单摘要、来源版本、重建命令、拒收与恢复，非包任务说明不适用>
timing = <集中 / 提前验证 / 核心双端交付>    blocks = <无或具体步骤与原因>
result = <待验 / 已有可复核证据 / 不适用及依据>    fallback = <已验版本与恢复办法>
```

**UI-275 示例**　原件、变体、恢复版按加号再按 ArrowUp，分别应见 0→1→2、0→2→3、0→1→2。W3a 复核 `UI-275-win-r01` 的 `52902e76` 和原生 100% 缺口。W3b 使用本期检查名 `UI-275-aunix-r01`，按 `3a1eeb0d` 核已验六窗及其范围，补真实鼠标与版本差额。新检查名只用于索引，不能当作已有回执。

### 9.3 两端集中领取和回填

1. M9～M13 各期开始只定接收人及冻结点。收尾前从各仓计划、无计划提交、依赖升级及缺陷并集建立 Mx-W、Mx-A。M3 复用 J01～03，M3.5 见下列 W 分工。
2. 在 Spark 做受影响并集，冻结各仓完整提交、锁、工具、目标 SDK、特性、来源键和独立预期。Windows 同步一次候选。Spark 按交付清单完整制备 x64 语言与应用包，分开 GNU、musl、静态约束，列每件摘要及依赖，按 §6.1 交付。Nix 发行包装按验证过的构建机执行。
3. 两案可并行。Windows 本机先工具链与编译器再图形。Aunix 来宾先逐件核身份、加载、入口和代表命令，再执行风险专项及真实桌面。共享键鼠时错峰。x64 默认每期一轮，首次高风险接口可由平台方早验。
4. 平台故障留各端，公共故障交 Spark。改动后生成新候选并标明哪些输入失效，受影响的两端分别补验。逐项交同版通过、等价复用、获准不适用或未闭结果，必验缺失阻止最终签收。

- W4 先列本期范围与采用版本。取件方核各仓 Git 主线、在途与归档目录、实施提交、已有交接和本期变更，不能只搜索模板。无登记的旧案按提交和历史记录补列，缺来源保留待查。以里程碑、仓、完整计划名、验收项、目标和检查名定位，版本单列。计划号冲突时不能合并两个来源。
- W1、W2、W3a、W3b 各写本案 §9。同一候选同一目标可去重。Windows 不运行 Linux/WSL 用例。W3b 的 Linux 程序只在来宾执行，宿主仅操作控制台。Git 文本不作脚本。D6 首版只覆盖已获准的 ace-syntax。
- 回填候选各仓 SHA、来源键、工具/锁、主机/目标、用例集合、执行数、结果、排除依据、首次失败、复验、负责人和回退。保留收据摘要与复核位置，原始材料按本仓清理规则处理。目录已清理且缺足够证据时重跑，不把历史摘要当作本次实跑。
- W4 按来源集合反查缺失、重复、旧版、待验和不适用。失败回归交责任仓，已归档来源不重开。修复后逐项核依赖传播，未受影响的结果用等价证明复用。缺签、环境阻塞或未闭合回归不得放行。M3.5 的 W4 交 S5d。后续两案直接交本期联合签收。

<a id="s4d-bundles"></a>
<a id="s4d"></a>

## 10. S4d · 从 Spark 或 Windows 制备 Aunix x86-64 语言包

本节用于[完整语言与标准库对照](../design/strategy/v06-m35-delivery-roadmap.md#s4d)。普通开发按 §9 交接。制备机只执行本机工具，包内的 x86-64 程序在已核实的 Aunix 上运行。Windows 原入口和 Spark 入口共用 [prepare_ace_linux.py](../../scripts/prepare_ace_linux.py)。

### 10.1 冻结并重建输入

两端确认相同的干净提交、同组依赖、Cargo.lock、语料和独立预期。按 §1 建空白轮次目录 `P`。Rust 需要宿主和 x86-64 Linux 的 musl、gnu 目标库。确认宿主 rust-lld、Zig、离线 provider 依赖、CPython 3.14 目标配置及来宾可用的 numpy、torch。设置 `ZIG` 和 `VM_LD` 为已验绝对路径。前者为宿主工具，后者为从目标代际核过的 Linux x86-64 链接器。

在 Spark 的专树根用 Bash 执行。若标准目标库仅装在计划专用工具链中，先在本会话指定该工具链的 `RUSTUP_HOME`。不要继承全局交叉编译参数或覆盖宿主编译器。

```bash
set -euo pipefail
test -z "$(git status --porcelain)"
REV=$(git rev-parse HEAD)
rustc -Vv
python3 -B scripts/aunix_cross.py configure --zig "$ZIG" --out "$P/x1"
python3 -B scripts/aunix_cross.py verify --toolchain "$P/x1/toolchain.json" --zig "$ZIG"
cargo build --locked -p auto-lang --bin auto-case --target-dir target
target/debug/auto-case migration-inventory --schema-version 2 \
  --suite crates/auto-lang/test/cases/language.suite.ad > "$P/inventory.json"
python3 -B scripts/ace_linux_inputs.py --inventory "$P/inventory.json" --out "$P/inputs.json"
python3 -B scripts/ace_linux_inputs.py --stdlib --out "$P/stdlib.json"
sha256sum "$P/inputs.json" "$P/stdlib.json" "$VM_LD" Cargo.lock scripts/ace_linux_suite.py
```

Windows 在 PowerShell 7 启用 `$ErrorActionPreference = 'Stop'` 和 `$PSNativeCommandUseErrorActionPreference = $true`，使用 `target/debug/auto-case.exe`，inventory 经 `Set-Content -Encoding utf8NoBOM` 写入。独立执行同一生成器并用 `Get-FileHash -Algorithm SHA256` 逐项核对。不需要 X1 描述文件。先核 821 例、2174 个声明格、115 个具名跳过及标准库五例十七格。新语料用 `--against` 对上一次已核输入逐键查差，需重新审查变化，不裁掉新增项。文件摘要包含末尾 LF，不能用文件中的 `input_sha256` 代替。

### 10.2 小包和全批

Spark 的 X1 描述只核宿主和工具身份。主包走 musl，动态 worker 和 provider 走 GNU 2.38。不要套用 X1 的 GNU 2.42 应用配置。宿主 rust-lld 由入口从 sysroot 选择，Spark 自动启用 x86 发射并封装 GNU ld 调用。`--elf-linker` 只交给来宾。

```bash
prep=(python3 -B scripts/prepare_ace_linux.py --zig "$ZIG" --elf-linker "$VM_LD"
      --spark-toolchain "$P/x1/toolchain.json")
"${prep[@]}" --out "$P/base"
"${prep[@]}" --out "$P/pilot" --language-cases av.parity.1078.baseline-value av.parity.1085.multifile-call
```

Windows 继续用原命令，以下示例的 `$zig`、`$elfLinker` 和 `$P` 均为 Windows 本机路径。

```powershell
python -B scripts/prepare_ace_linux.py --out "$P/base" --zig $zig --elf-linker $elfLinker
python -B scripts/prepare_ace_linux.py --out "$P/pilot" --zig $zig --elf-linker $elfLinker --language-cases av.parity.1078.baseline-value av.parity.1085.multifile-call
```

两份 base 与 pilot 在同代来宾通过公共阶段，且 pilot 三端分别得到 14、42 后才扩批。两机各自读取本机重建的 `inputs.json`，依次使用 `batches.lang-01` 至 `batches.lang-12` 的 `selector` 和整个 `args` 数组。每批只允许 `--language-modules` 或 `--language-cases` 之一，拒绝空数组。泛型三批各 40 例，不能替换成整个模块。以下从 Spark 逐批制备，磁盘紧张时逐批交付、核验与回收。

```bash
for batch in lang-{01..12}; do
  test "$(git rev-parse HEAD)" = "$REV"
  python3 -B - "$P" "$batch" "${prep[@]}" <<'PY'
import json, subprocess, sys
from pathlib import Path
p, name = Path(sys.argv[1]), sys.argv[2]
item = json.loads((p / 'inputs.json').read_bytes())['batches'][name]
option, args = item['selector'], item['args']
if option not in ('--language-modules', '--language-cases') or not isinstance(args, list) or not args:
    raise ValueError(name)
subprocess.run([*sys.argv[3:], '--out', p / name, option, *args], check=True)
PY
done
"${prep[@]}" --out "$P/stdlib" --stdlib-spec "$P/stdlib.json"
```

每包使用新的输出路径，独立复核 `*-preparation/commands.json` 和 `manifest.json`，逐项匹配预期诊断及准备状态。交出制备机、批名、提交、目标、锁、输入、清单及 suite 文件摘要。Windows 与 Spark 不互用编译产物。

### 10.3 Aunix 实跑、离线核对和回退

按 §6 核目标、代际、渠道和外部摘要。两份候选在隔离目录串行验收。先在包外核全部文件、清单和 suite 摘要，禁止直接执行未验证脚本。用本轮已验证的 Python 和独立的 `REV`、`SHA`、`SUITE_SHA`。下例 `B` 为一份 pilot 的绝对目录，`RUN` 为新的尝试名。受测入口要求正常的 0022 文件模式掩码。

```bash
set -euo pipefail
test "$(uname -sm)" = "Linux x86_64"
test "$(readlink -f /run/current-system)" = "$GENERATION"
test "$(umask)" = 0022
test "$(sha256sum "$B/manifest.json" | cut -d' ' -f1)" = "$SHA"
test "$(sha256sum "$B/ace_linux_suite.py" | cut -d' ' -f1)" = "$SUITE_SHA"
for stage in hello repl discover tests language; do
  out="$(dirname "$B")/$RUN-$stage"
  "$PY" -B "$B/ace_linux_suite.py" --bundle "$B" --revision "$REV" \
    --manifest-sha256 "$SHA" --stage "$stage" --out "$out"
  test -s "$out/result.json"
done
```

base 只做前四阶段，十二批最后一项为 language，独立 /4 的最后一项改为 stdlib。逐阶段记录实际退出、结果和原始双流。失败保留首轮，复测不得放宽截止。使用[比较器](../../scripts/compare_ace_linux_results.py)文件头的索引格式。索引目录下保留 `W/<批名>/manifest.json`、同目录的计划 JSON 和各阶段独立结果目录，S 同理。每次尝试一行，`streams_sha256` 取结果目录中除 result.json 外的文件名到 SHA-256 映射，按键排序、紧凑 UTF-8 JSON 无末尾 LF 再取 SHA-256。失败的残留工作目录单独留证。重放行增加前轮结果摘要 `previous_result_sha256` 和实际 `reason`。索引用 `revision`、`generation`、`receipts` 三字段，由目标验证人另交文件摘要。不得从包内自报值生成可信预期。

```bash
python3 -B scripts/compare_ace_linux_results.py \
  --language "$P/inputs.json" --language-sha256 "$INPUTS_SHA" \
  --stdlib "$P/stdlib.json" --stdlib-sha256 "$STDLIB_SHA" \
  --index "$P/H4.json" --index-sha256 "$H4_SHA" --out "$P/audit.json"
```

单批可用 `--pair pilot/language` 和仅含该对的索引排查。完整签收须核全部批次、两端来源、声明、预期、首败、执行和清理。制备或业务不一致时保留上一已验版本，退回 Windows 原入口，重验 Hello 与多文件 pilot，修复后再切回 S 对照。

**版本。** 历史生产提交 `619b02003a`，后续只改离线工具，核验原始回执用 `b7d8700659` 或等价的主线版本 `901a09d011`。以后重建必须让两端制备提交、锁及输入一致。

**等量成本。** 1397 的 12 批制备 W/S 为 1302.140/892.119 秒，传输 434.584/406.890 秒，目标有效轮含公共阶段 188.478/175.357 秒，S 的 torch 首次超时轮另计 33.768 秒。独立 /4 制备 450.673/108.930 秒，缓存状态不同。用空 Cargo target、同锁、离线依赖、4 路 debug 构建 Hello 宿主生成器，加 musl 文本对象和实际 AV/AC 发射，W 冷/热/单改 52.017/0.530/0.528 秒，S 为 37.199/0.277/0.271 秒。单改只把 Hello 字符串末尾的感叹号改为问号。这组子任务不含全批或目标运行。

结果只支持已验同源语料与工具组合。Windows 原生命令验证、Aunix x64 实跑、未验的宿主条件装配和桌面发行仍分别处理。项目未切换全局默认，C 联调记录不抵扣正式 B/A 交付。
