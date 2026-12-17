# M3.5 · Spark 计划执行指南

供 [首批计划](../design/strategy/v06-m35-delivery-roadmap.md#first) 使用。下列命令是待验证入口。用户本轮只批准规划。接到具体实施分派后再按当前仓规则执行。

## 1. 接手单案

1. 先在主检出读计划的仓名、编号、修订、状态、§8 与 §9。核实际分支、主线采用提交与同组依赖。只有该案执行者写本案代码，进度留主检出。一个计划只用一套实施树和分支。Spark 若通过独立检出工作，先核负责人已采用的同步方式与目录映射，避免 Windows 与远端各有一份可修改实现。未同步修改不能用另一个检出的提交号代替。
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

每个 T 项在 §9 写 V/AC、采用提交、命令、必要数值、正负控、首次失败、重放及下一位可执行的动作。额外写清谁拥有当前共享文件、何时可接手。未验项禁止勾选，未批准扩面回 §10 的对应负责人。复审逐项从输入追到消费者，核缺口与假通过。归档折叠摘要和重建方法，核对本地及远端实际落点和留存，按仓内守卫及登记规则清理。不能仅把远端路径留给下一案。
