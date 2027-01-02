# PLAN-1520 在 Spark 重建实验编译器和 SDK

本文覆盖 [1520](../plans/archive/1520-aace-native-baseline.md) 的 V-01～V-04 制备、诊断、独立三代核对与正式 A/A 重建流程。保留产品默认 RACE，隔离所有实验件。不得把此目录交给普通认证、Windows 签收或 SDK 发布流程。

## 1. 工具和输入

从本案专树根运行。组内 auto-parser 固定为 `58dfaa8437`，auto-down 为 `ec81459e1b`。历史起点是 [1515 第一路](m8-three-path-recovery.md) 已验证的 Gen1，SHA-256 为 `d0322cf68e806fb04f0b744d579da8e97b8b13cbf4900db6144b6c83c3478124`。把本次独立领取的只读副本放在已登记的 P 下，用绝对路径设置 SEED。缺少种子时先按 1515 恢复并核验，禁止给其他二进制补签。

```bash
set -euo pipefail
export P="$HOME/autostack/plan-artifacts/plan-1520"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp"
export CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_PROFILE_DEV_DEBUG=0
export CARGO_TARGET_DIR="$PWD/target" AUTO_PARSER_DIR="$(realpath ../auto-parser)"
export ACE_LINUX_ELF_LINKER="$(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
ulimit -s 32768
mkdir -p "$TMPDIR"
test -f "$SEED"
cargo build --offline --locked -p ace-aac-gen1-conformance --bin gen-next
cargo build --offline --locked -p ace-aac-bridge --bin ace-aac-bridge
cargo build --offline --locked --profile runtime-dev -p ace-collections-runtime -p ace-text-runtime
cargo --config 'profile.dev.package.sha2.opt-level=2' build --offline --locked -p auto-lang-ace-host --example m8-aace-cli
cargo --config 'profile.dev.package.sha2.opt-level=2' build --offline --locked -p ace-aac-gen1-conformance --example aace-prepare-aa2r
python3 -B scripts/test_aace_native_cycle.py
python3 -B scripts/test_aace_cycle_sdk.py
```

## 2. 从种子分别冷建 Compiler 和 Boot

每次都新建根。临时目录、SDK 与工程输出彼此分离。仅在诊断轮用 strace。生成入口禁止指定额外的超时参数，要求显式 Linux ARM64 和禁用缓存。编译父件从上一次成功发布的独立摘要定位。

```bash
R=$(mktemp -d "$P/replay.XXXXXXXX")
G="$R/generations"
cycle=(python3 -B scripts/aace_native_cycle.py)
"${cycle[@]}" --suite prepare --root "$G" --seed "$SEED"
for kind in compiler boot; do
    strace -f -qq -s 512 -e trace=execve -o "$R/$kind.trace" \
        "${cycle[@]}" --suite generation --kind "$kind" --number 1 --root "$G" | tee "$R/$kind-1.stdout"
    "${cycle[@]}" --suite inspect --kind "$kind" --number 1 --root "$G"
done
```

核对 Compiler 探针 42 和 Boot 宽退出 1123076701。独立冻结的源码摘要按 inventory 顺序对每行“模块名、空格、文件 SHA-256、LF”拼接取 SHA-256，含入口、生成前端和可达标准库。Compiler 76 个模块，Boot 92 个。新源码须先独立核定本案脚本中的 SUBJECTS，不能读取待验后代来更新期望。

## 3. 从源码装配 SDK 并重放用户工程

AAV 和生成器由已准入种子编译。AA2R 的五个源文件由 Direct AC 宿主制备，核静态 ELF 和版本，未验证 AA2R 自译。实际运行生成器并核五模块。工具制备全部在工程待测段外。

```bash
python3 -B scripts/aace_cycle_sdk.py --generation "$G/compiler-1" --root "$R/tools"
pin=409d7720dc7a5d9c3f3af848db49648dc18fb95022b440137e18c6c86b5de5b1
for suite in control recovery; do
    "${cycle[@]}" --suite "$suite" --root "$R/$suite" --sdk "$R/tools/sdk" --sdk-digest "$pin"
done
SDK_RUN="$R"
C="$R/control/control.json"
CONTROL_SHA256=$(sha256sum "$C" | cut -d ' ' -f 1)
"${cycle[@]}" --suite replay --root "$R/replay" --sdk "$R/tools/sdk" --sdk-digest "$pin" \
    --control "$C" --control-sha256 "$CONTROL_SHA256"
```

此摘要对应本案工具和源码。若有差异，先核实全部生产者、运行库和前端。control 记录单次 CLI、AAC 实参和预算、Bridge 双向帧、对象、链接、执行与独立退出值。8 个成功样本、2 个准确拒绝及文本能力缺口分列。文本预期 42，当前 `bridge.capability` 拒绝，不能计作成功。recovery 在独立 SDK 副本上损坏编译器和旧 ABC，检查拒绝前未启动子工具、原 ELF 不变，恢复 SDK 后同缓存下重新编译并取得 42。

在 control.json 中按 case 读取 `phase_bounds`。cli_us 是 CLI 从 execve 至退出的一段墙钟，children_us 列出每个子进程的运行区间，residual_us 为差额。ld.lld 和 rust-lld 在同一 PID 只计一次。未经过的阶段不填零。Bridge 子进程区间给出该次请求所有内部发射步骤合计的宽松上界，其中包含启动、等待和协议成本。该区间不能用作纯发射时间，外层诊断总耗时也不能和子进程区间相加。

replay 在新目录中去掉 strace，以独立预期和刚保存的控制摘要核对所有工程的源码、命令终态、诊断和可执行结果。缺失、重复、换序或更换 SDK 都会中止。该模式只验证去掉追踪后结果的一致性，两条工程序列仍然并行。重放资格不等于正式计时资格。

## 4. 后代接力

```bash
for n in 2 3; do
    parent=$(sed -n 's/^experiment compiler .* receipt_sha256=//p' "$R/compiler-$((n-1)).stdout")
    for kind in compiler boot; do
        strace -f -qq -s 512 -e trace=execve -o "$R/$kind-$n.trace" \
            "${cycle[@]}" --suite generation --root "$G" --number "$n" --kind "$kind" \
            --parent-sha256 "$parent" | tee "$R/$kind-$n.stdout"
    done
done
```

每个编号取前一代 Compiler 作父件。后代要核对上次成功发布时另存的标准输出，不能只信任代际目录里的 pin。900 秒只约束单次父编译进程，Bridge、链接及执行另有独立限制。失败时保留原始材料，停止依赖该结果的步骤。冷建一代成功不能证明二代与三代已收敛。gen-next 的 bridge_ms 包含 ABC 解码、请求装配及对象拆分，probe_ms 也包含指纹计算。两项均为该区间内部工作的上界。

## 5. 复核 1490 候选

这一步只依赖已验证的 compiler-1 和对应的用户工程，调试器只启动自己的子进程。采样、首个调用现场和准确计数均独立于性能对照。下列 C 来自第 3 节，CONTROL_SHA256 取该轮写完后独立保存的 control.json SHA-256。更换 SDK 或重跑工程要重新取值。

```bash
cargo --config 'profile.dev.package.sha2.opt-level=2' build --offline --locked \
    -p ace-aac-gen1-conformance --example aace-mir-census --example mir-hotspots
python3 -B scripts/test_aace_cycle_hotspots.py
C="$R/control/control.json"
T="$R/hotspots"
mkdir "$T"
for phase in micro-build micro census f14 no-template clean hosted platform; do
    out="$phase"
    if [ "$phase" = micro-build ]; then out=micro; fi
    python3 -B scripts/aace_cycle_hotspots.py --phase "$phase" --root "$T/$out" \
        --generation "$G/compiler-1" --control "$C" --control-sha256 "$CONTROL_SHA256"
done
```

先核准入后的 ABC、链接输入与 ELF 中的函数符号，再逐函数查同一基本块内仍有效的同一视图。对应的机器指令也要核实。F14 的七个调用点按地址依次触发 17、17、17、17、17、9、9 次。无模板对照全部为零。求长次数只证明代码实际执行。若缺少合法复用的视图，不能据此推荐消除规则。

`clean` 和 `hosted` 用原生 CLI 产物和独立 AV 双重核验。平台样本取 1068 的 T-17，验证能力与可达性。只用被打断的指令地址计算互斥份额，最近 Auto 调用者和包含子调用的栈计数各自独立。保留截断深度、无法解析的调用者和未知地址。对照输出或分配失配时停止归因。

## 6. 核对集合工程的 Bridge 内部调用

第 3 节完成后可独立执行。使用当轮 SDK 原路径和保存的控制摘要，准备未使用的输出目录。只在 Spark 上由 GDB 启动本轮专有的子进程。

```bash
python3 -B scripts/test_aace_bridge_witness.py
python3 -B scripts/aace_bridge_witness.py --control "$C" --control-sha256 "$CONTROL_SHA256" \
    --sdk "$R/tools/sdk" --root "$R/bridge"
```

取该轮 `hosted` 的单个 `List<int>` 请求，在普通 worker 和调试 worker 各重放一次。两次响应都要与原始记录逐字节一致。逐个核对入口、支持对象、退出垫片和包装对象的顺序、长度及摘要。已有符号、调用顺序或对象不符时应先复查工具和输入，不能继续沿用本轮阶段划分。

`witness.json` 保存 39 次实际调用和 3 个从 builder 创建至结束的组合区间。布局准入分别出现在 admit 与 emit 内。用调试子进程的 schedstat 记录 CPU 时间，`self_cpu_ns` 是每个区间扣除直接子区间后的余量。只累加这些余量，其和须等于 execute 的 `total_cpu_ns`。断点有扰动，CPU 时间也不包含进程等待。保留 `timing_eligible=false`，只用来核对这一请求的执行路径，不能推算无探针耗时上界、代际成本或优化收益。

## 7. 分离文本工程的两个失败位置

用第 3 节原始控制检查 [D-1520-01](../plans/KNOWN-DEBT-AND-RISKS.md)。这一项独立于后代制备和 GDB。若新 CLI 已能构建该工程，先重新评估缺口，不再使用本诊断的原始拒绝判据。

```bash
python3 -B scripts/aace_bridge_witness.py --text-gap --control "$C" \
    --control-sha256 "$CONTROL_SHA256" --sdk "$R/tools/sdk" --root "$R/text-gap"
```

同一工程 `fn main() int { return "abc".len() + 39 }` 的 `run --project` 应返回 i32:42。保留 `build --verify-run` 原有的拒绝和无 ELF 记录。先把控制记录里的请求原样交给同一 Bridge，核对相同的 `bridge.capability` 拒绝。再独立测试仅列出 `ac.runtime.text.v1` 的请求。该项仅适用于声明这一项纯文本能力的 profile 3 样本，不能据此自动授予其他能力。

重放用原 ABC，检查五个对象，再按 CLI 的链接顺序对照两次。缺少文本库时应定位到未定义符号 `ac_rt_text_scalars`。仅加同一 SDK 清单中的 `libac_text_runtime.a`，静态 ARM64 探针应返回 42。结果写入 `text-gap.json`。原 CLI 仍需由负责人验证，此探针不能用作 SDK 签收或计时样本。

## 8. r2 独立制备与三代核对

本节从第 1 节开始，单独在 Spark 建新根。原第 4 节仍为 900 秒基线，保留两次 Compiler-2 和一次 Boot-2 超时。不要将本节产物交给第 3、5 节或普通认证。这里的制备结果只回答能否从种子重新构建并收敛。阶段耗时受追踪、并行和系统占用影响，所有收据均标记 `timing_eligible=false`。

### 8.1 冻结工具与制备入口

首代由 1515 的已验种子编译，预算 900 秒。此后每一代的 Compiler、Boot 均由上一代 Compiler 从全套源码产生，只有这两条路径的父编译进程上限为 3600 秒。Bridge、链接及运行探针保持原预算。不要给 gen-next 加位置秒数。专用模式需要显式 `--preparation`、末级目录 `preparation-3600`、已核实验清单和独立摘要。普通实验与制备实验交叉使用须在创建子件前失败。

```bash
python3 -B scripts/test_aace_preparation_check.py
cargo --config 'profile.dev.package.sha2.opt-level=2' build --offline --locked \
    -p ace-aac-gen1-conformance --bin gen-next
D=$(mktemp -d "$P/r2-rebuild.XXXXXXXX")
R="$D/run1"
G="$R/preparation-3600"
mkdir "$R"
printf 'owner=auto-lang PLAN-1520 Codex Spark\npath=%s\nstatus=in-flight\npurpose=disposable preparation target\n' \
    "$D/target" > "$D/owner"
cargo --config 'profile.runtime-dev.package.ace-collections-runtime.opt-level=3' \
    --config 'profile.runtime-dev.package.ace-text-runtime.opt-level=3' \
    build -vv --locked --offline --target-dir "$D/target" --profile runtime-dev \
    -p ace-collections-runtime -p ace-text-runtime > "$D/runtime.log" 2>&1
ARCHIVE="$D/target/runtime-dev/libace_collections_runtime.a"
HASH=$(sha256sum "$ARCHIVE" | cut -d ' ' -f 1)
cycle=(python3 -B scripts/aace_native_cycle.py --preparation)
"${cycle[@]}" --suite prepare --root "$G" --seed "$SEED" \
    --runtime "$ARCHIVE" --runtime-sha256 "$HASH" > "$R/seed.stdout"
cmp "$R/seed.stdout" "$G/seed/experiment.json"
```

核实实际两库 rustc 参数为 opt-level=3、panic=abort、debug-assertions=on。检查来源、配置和成员后保留各轮归档的原始 SHA-256。不同目录下 Rust 归档成员的文件名可能有差异，不能忽略任意字节变化。r2 首轮与 r1 的归档差异仅在长文件名表的 36 个后缀，453 个普通成员内容全部一致。

### 8.2 在同一 Bash 会话中逐代运行

每对可并行，只读同一父件，分开临时目录。按本案 Spark CPU 组和 `/usr/bin/python3` 记录 execve。保留文件名、调用顺序、参数、标准输出和独立错误流，后续核验会检查这些输入。整命令时间可能超过父编译上限。任何一条指令失败都要保留当轮原始目录。

```bash
run_preparation_kind() {
    local kind="$1" cpus="$2" tag="$1-$n" rc=0
    mkdir "$R/tmp-$tag"
    export TMPDIR="$R/tmp-$tag"
    date -Is > "$R/$tag.start"
    { time nice -n 15 taskset -c "$cpus" strace --seccomp-bpf -f -qq -s 640 \
        -e trace=execve -o "$R/$tag.trace" "${cycle[@]}" --suite generation \
        --root "$G" --number "$n" --kind "$kind" "${parent[@]}" \
        > "$R/$tag.stdout" 2> "$R/$tag.stderr" || rc=$?
    } 2> "$R/$tag.time"
    date -Is > "$R/$tag.end"
    echo "$rc" > "$R/$tag.exit"
    return "$rc"
}
parent=()
for n in 1 2 3; do
    run_preparation_kind compiler 15-19 & a=$!
    run_preparation_kind boot 5-9 & b=$!
    rc=0
    wait "$a" || rc=$?
    wait "$b" || rc=$?
    test "$rc" -eq 0
    for kind in compiler boot; do
        tag="$kind-$n"
        pub=$(sed -n 's/^experiment [a-z]* .* receipt_sha256=//p' "$R/$tag.stdout")
        test "$pub" = "$(sha256sum "$G/$tag/experiment.json" | cut -d ' ' -f 1)"
        "${cycle[@]}" --suite inspect --root "$G" --number "$n" --kind "$kind" > "$R/$tag.inspect"
    done
    pin=$(sed -n 's/^experiment compiler .* receipt_sha256=//p' "$R/compiler-$n.stdout")
    [[ "$pin" =~ ^[0-9a-f]{64}$ ]]
    parent=(--parent-sha256 "$pin")
done
python3 -B scripts/aace_preparation_check.py --root "$G" > "$R/fixed-point.json"
```

核验先读独立保存的 seed.stdout、各代 stdout 与进程轨迹。每次父编译、Bridge worker、LLD 驱动和实际链接器、子镜像及探针摘要检查都应出现。对照链接收据核实完整输入顺序，追踪记录截断的长参数只能证明可见前缀。核对 Boot 的进程退出低字节 93 时，还必须验证完整结果 1123076701。Compiler 的冒烟样本须实际编译并验证 42。每类分别比较第 2、3 代 ABC 和 ELF 的完整字节、链接对象有序名称与 BLAKE3 摘要。临时对象由链接器正常清理，因此对照对象使用产出时已逐个核过的清单。不要比较含路径和父摘要的整份代际收据来判定收敛。

## 9. 汇总功能基线

第 3 节保留的 `SDK_RUN` 和第 8 节的 `R` 是两个独立目录。先核原始来源和摘要，再将只读输入清单的摘要保存到清单外。该入口以 `P` 为只读范围，只在标准输出返回结果。它核对 SDK 制备来源、11 项有追踪和无追踪的工程记录、坏件恢复、基线首代和另行重建的三代产物。

本次 900 秒历史记录按顺序传入原始 Compiler-2、独立库 Compiler-2、独立库 Boot-2 三份日志。仅当重放环境没有该轮材料时，才用空数组并将 900 秒后代标记为未验证。归档后仍以计划里的历史记录为准。不要将 3600 秒结果填入 900 秒分母。

```bash
B="$R/baseline-inputs.json"
history=("$P/probeNext.log" "$P/dev-runtime/compile-2.log" "$P/dev-runtime/boot-2.log")
python3 -B - "$SDK_RUN" "$R" "$B" "${history[@]}" <<'PY'
import hashlib, json, sys
from pathlib import Path
standard, prepared, output, *logs = map(Path, sys.argv[1:])
def bind(path):
    return dict(path=str(path), sha256=hashlib.sha256(path.read_bytes()).hexdigest())
files = dict(sdk=bind(standard / "tools/prepare-sdk.json"),
             control=bind(standard / "control/control.json"),
             replay=bind(standard / "replay/replay.json"),
             recovery=bind(standard / "recovery/recovery.json"),
             fixed_point=bind(prepared / "fixed-point.json"))
timeouts = [dict(bind(path), kind=kind) for path, kind in
            zip(logs, ("compiler", "compiler", "boot") if logs else (), strict=True)]
with output.open("x") as dest:
    json.dump(dict(schema="aace-baseline-inputs/1", files=files, timeouts=timeouts), dest, indent=2)
    dest.write("\n")
PY
B_SHA=$(sha256sum "$B" | cut -d ' ' -f 1)
python3 -B scripts/aace_native_cycle.py --suite baseline --root "$P" \
    --control "$B" --control-sha256 "$B_SHA" > "$R/functional.json"
```

退出 0 表示记录相互一致。逐项查看 `projects`、`recovery`、`baseline_900.failures` 和 `preparation_3600`。本轮文本工程仍是 gap，900 秒后代仍为 timed_out，独立制备固定点不具备计时资格。正式 A/A 见第 10 节，发布验收另行执行。

## 10. 在 Spark 复跑正式 A/A

使用本案冻结计量提交（r3 计量提交 `0b9cc3f8da`）。先按第 1 节备齐 dev 工具并完成第 2～3 节的功能对照。第 8 节的独立制备和第 9 节的功能报告没有计时资格。锁定同组依赖及所有输入之后，保持专树干净。后案需要在各自专树重新生成对照、逐项审查控制收据及预期输出，独立冻结新摘要。不能复制本案测量根或把新摘要自动当作可信输入。

本轮以 `control-checks/bound/control.json` 的 11 个实路结果约束工程，以 `verified/{compiler,boot}-1.json` 的源、ABC、ELF 和大小约束冷建。原始耗时不读入统计。对照摘要固定在 `scripts/aace_aa.py`。控制收据含绝对路径、PID 和时间，因此新一轮对照会有不同摘要。以下命令供已建立该对照的本案使用。工具准备和每次计量都要用未使用的新根。默认采用 `strict` 独占模式；在 20 核 Spark 上按 r3 裁定忽略无关外部干扰时，显式传入 `--pinned-cores`（`freeze`、`run`、`verify` 三段须一致，禁止跨模式混验）。

```bash
T="$P/t04/tools"
mkdir -p "$P/t04"
mkdir "$T"
aa=(taskset -c 15-18 python3 -B scripts/aace_aa.py)
pre=(taskset -c 15-18 python3 -B scripts/aace_native_cycle.py)
"${pre[@]}" --suite prepare --root "$T/base" --seed "$SEED"
"${pre[@]}" --suite generation --root "$T/base" --kind compiler --number 1 | tee "$T/compiler-1.stdout"
taskset -c 15-18 python3 -B scripts/aace_cycle_sdk.py --generation "$T/base/compiler-1" --root "$T/package"
for x in scripts/test_aace_aa*.py; do python3 -B "$x"; done
# 默认 strict 独占；共享 20 核 Spark 绑核模式在 freeze/run/verify 均加 --pinned-cores
R="$P/t04/aa02"
"${aa[@]}" freeze --pinned-cores --root "$R" | tee "$R.pin"
PIN=$(cat "$R.pin")
"${aa[@]}" run --pinned-cores --root "$R" --pin "$PIN" | tee "$R.main.log"
```

调度器持有 `$P/cycle.lock`，通过 `taskset -c 15-18` 固定 4 颗同构 Cortex-X925 `performance` 核，不中断外部任务。每对开跑前至少观察 2 秒，运行中每 500 ms 采样全机进程及固定组租约，记录间隙与读取竞争。`strict` 模式下识别到外部构建、测试、租约，采样间隙超过 2 秒，或约 2 秒观察窗中外部单进程 ≥0.8 核、合计 ≥2 核，均作整对排除。`pinned-cores` 模式下仍强制采样间隙 ≤2 秒并把所有外部作业、租约与 CPU 峰值如实记入 `external_observations`，不隐瞒外部负载，同时不因无关后台进程排除配对。完全落入两次采样之间的短命进程可能漏采。RSS 由 wait4 包装器在启动期每 1 ms、随后每 10 ms 采集进程树，共享页可重复统计；内核高水位是单进程最大值。CPU 和块 I/O 覆盖冷建命令及各次 CLI。外层断言、工程写入和记录开销体现在墙钟，不将嵌套时段相加。

查看 `window-waits.jsonl` 与每个尝试的 `event.json`。受干扰记录和配对顺序继续参与摘要链。不要删除慢行或复用单臂。运行中断、工具或身份改变要保留首败，核实原因再另起完整计量根。退出 0 本身不能证明完成。

```bash
# LOG 指向出现 complete 的那次独立命令日志；verify 须与 freeze/run 使用同一模式开关
SEAL=$(awk '$2=="complete" {print $3}' "$LOG")
test "${#SEAL}" = 64
"${aa[@]}" verify --pinned-cores --root "$R" --pin "$PIN" --seal "$SEAL" > "$R.verified.json"
```

D 每臂 10 轮，AB、BA 交错。每轮新建工程与缓存。clean、body、undo、signature、arity、missing、restore、reopen 在同一双模块工程依次进行，hosted 和 arithmetic 用单模块路径。每例从写入或重开前计至独立断言，两项拒绝单列。每次核新工作目录和每份产物，不宣称缓存命中。文本能力缺口（[D-1520-01](../plans/KNOWN-DEBT-AND-RISKS.md)）不进入分母。M 无合法候选。

Boot 单独冷建一对验证宽退出。B 每臂 6 轮，每次从 1515 种子以原 900 s 通道实编 Compiler，完成 42 断言后装配独立 SDK，运行四批。各批与 D 同输入同权重，项目缓存独立。`cold_plus_1` 和 `cold_plus_4` 分别从本次重建前到第一批、第四批最后断言，第一批是四批的实际前缀。`warm_1` 至 `warm_4` 仅含同件上各批工程首个编辑前至末个断言。只观测首代冷建，原后代超时仍单列。工程阶段用第 3、6 节的诊断区间归因，不将跟踪和调试时间计入正式样本。

P90 取排序第 N−floor(N/10) 项。相对差为 (B−A)/A，噪声下限取相对差绝对值及两臂各自 MAD/中位的最大值。先核每项完整分母，再对照 [专项门槛](../design/strategy/v06-ace-performance-roadmap.md#gates)。两臂同版本，不认领优化收益。本案 r3 `aa02` 实测噪声下限：D/body P90 为 1.102%，B/cold P50 为 0.172%，B/cold_plus_1 P50 为 0.189%，B/cold_plus_4 P50 为 0.194%，B/warm_1～4 P50 为 0.220%～0.380%。

## 11. PLAN-1492 同版本组合复验、2×2 交互归因与 1522 交接

在已合入 1561/1562/1583/1485/1486/1488/1489/1584/1585/1586 的同提交（`a1e83643f4`）上，复用 `$P/build1492` 的隔离 `gen-next`、`seed`（PLAN-1515 `previous-ace.exe`）、`boot-1` 与 `compiler-1`，通过单一命令执行 V-01～V-04 组合复验与 `handoff_1522.json` 生成：

```bash
export P="$HOME/autostack/plan-artifacts/plan-1492"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" ACE_PINNED_CORES=15-18
export ACE_LINUX_ELF_LINKER="$(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
python3 -B scripts/test_aace_native_cycle.py
python3 -B scripts/aace_native_cycle.py --suite combined --root "$P"
```

- **保留（无条件常驻）**：`PLAN-1561`（AAC 热点）、`PLAN-1562`（`auto-parser` `p_hint` `O(1)`）、`PLAN-1583`（`collections_lower.rs` 标量快路径）、`PLAN-1488`（Bridge 驻留早释 `VmHWM -28.56%`，`1489` 前提）。
- **保留（显式可开关 / 一键回退原路）**：`PLAN-1486`（`--experimental-fn-cache <abs_dir>`；关闭：省略或 `--no-cache`）、`PLAN-1489`（`--experimental-parallel-threads 4`，依赖 `1488`；关闭：`--experimental-parallel-threads 1`）、`PLAN-1584`/`1585`（L1/L2 磁盘增量缓存；关闭：`--no-cache`）、`PLAN-1586`（`m8-aace-cli --ace-impl=auto session`；关闭：单次 `build` / `--no-cache`）。产品默认仍保持 RACE，不改默认开关。
- **否决 / 撤回 / 不适用**：`PLAN-1484`/`1487`（已撤回）、`PLAN-1490`/`1491`（不适用，0 合法同块重复 `len`）、`PLAN-1540`（否决，`-2.80%` 低于噪声与门槛并已回退）、`PLAN-1521`（否决非默认：`opt=none` / `regalloc=single_pass` 均不采用，保持 `speed + backtracking`）、`PLAN-1485`（定量否决，`define_function = 93.01%`）。
- **Spark `cpu15-18` 同版本实测（0 排除）**：
  - **D 臂（4 模块日常工程，N=10，A/A 噪声 `0.736%`）**：原路 P90 `196.38 ms` → 常驻会话 `55.04 ms`（`-71.97%`）、单次 L1+L2 `191.46 ms`（`-2.51%`）、组合 `45.39 ms`（**`-76.89%`**，`I = -4.73 ms` 超加性协同，`<= 2000 ms`）。
  - **B 臂（81 模块 `s-project` 4,177 单元，3 轮交错，A/A 噪声 `0.253%`）**：原路 `4,762.96 ms` → 并行 `N=4` `2,694.24 ms`（`-43.43%`）、L3 函数缓存 `1,618.27 ms`（`-66.02%`，4,177/4,177 命中、0 发射、0 ISA 读取）、组合 `1,492.74 ms`（**`-68.66%`**，`I = +1,943.19 ms` 诚实次加性重叠，全格 ELF 逐字节一致 `91053b876125961f...`）。
- **未覆盖项与 1522 交接**：三代固定点 `Gen2 == Gen3`、隔离重定位 SDK 与守卫化三路恢复交 [PLAN-1522](../plans/1522-aace-optimized-bootstrap-recovery.md)；Windows x64 / Aunix 平台签收与 RACE→AACE 产品默认切换均不在本案范围。

## 12. PLAN-1522 优化后三代固定点、守卫化三路恢复与 M8.5 差异交接

在承接 1492 归档的主线提交（`2a840cedca`）上，完成 `prepare_m7_aa2r_closure_native.rs` 闭包模块对账（补齐 `frontend_cache.at`/`parse_page_cache.at`，127 文件离线零种子自证）、`m8_c1_three_path_recovery.py` §5.3 逐树守卫清理（零 `--force`、零 `rmtree` 兜底、禁全仓 `prune`，18/18 单测含守卫拒绝/陌生目录零移除反控）与 `m8-aace-cli run` 的 L1 直通修复（零修改既有 M8-B4 标准）：

```bash
export P="$HOME/autostack/plan-artifacts/plan-1522"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" ACE_PINNED_CORES=15-18
export ACE_LINUX_ELF_LINKER="$(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
./target/release/examples/prepare_m7_aa2r_closure "$P/closure"
python3 -B scripts/test_m8_c1_three_path_recovery.py
python3 -B scripts/test_m8_sdk_package.py
python3 -B scripts/test_aace_native_cycle.py
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
python3 -B scripts/aace_native_cycle.py --suite bootstrap --root "$P"
```

- **V-01 三代冷建固定点（`--no-cache`，全部在原 900 s 预算内完成）**：`Gen1` `compiler=40f751c8ef5c134e`（`304.2 s`、`s.abc=8,362,203 B`）、`boot=3e18a1a37ebb32fc`（`579.8 s`、`exit=1128033384`）→ **`Gen2 == Gen3` 零字节固定点**：`compiler-2 == compiler-3 = a2423298be4dd5d7...`（`396.2 / 386.2 s`、`s.abc = 8,362,455 B ≤ 8 MiB`、余量 `26,153 B`），`boot-2 == boot-3 = 3e18a1a37ebb32fc...`（`750.7 / 746.6 s`、`exit=1128033384`、`MN-COLL live=0`）；Gen3 直编 `auto-parser-auto.elf`（`4a1613e66df832c4...`，`23.83 s`）5/5 前端逐字节一致；错父件/普通 `gen-next` 拒实验件/单字节篡改全检出。
- **V-02 守卫化三路独立恢复（完整 Gen3，禁用 `--skip-gen3`）**：路径 1（历史种子 `previous_ace`）、路径 2（127 文件零外部依赖离线 AA2R 快照 `b40f1168862819e2...`）、路径 3（冻结 `v0.6-M7` RACE 在逐树守卫下跨代）三路 0 字节收敛至同一 `target_candidate_digest = 0750bd2269c9cc87...`、`sdk_digest = f270a5d32ddae412...`、`replay_receipt_sha256 = 7bb4cb3a49a85521...`，`leftover_worktrees = 0`、`symlinks_total = 0`，`--validate-receipt` 通过。
- **V-03 / V-04 隔离重定位 Gen3 SDK、性能复核与 M8.5 差异交接**：`gen3-sdk`（`a6f23a26a7c66361...`）通过 `m8_sdk_package.py --verify-relocated`（产品 5 命令、v1→v2 升级与坏件回退、5 项负控与默认 RACE 保持）、常驻会话 42→43→42 与取消回退；Gen3 SDK 上 D 臂（`N=10`，0 排除，A/A 噪声 `1.60%`）关态 P90 `216.84 ms` → 保留组合 **`58.13 ms`（`-73.19%`，`≤ 2000 ms`）**。`m85_handoff_diff.json` 保留既有 M8.5 冻结件，标明相对 `10de5fcf47` 的 5 项工具/源码摘要变化与待重验站点（`windows_x64_msvc`、`aunix_x86_64`），不改默认产品实现（RACE）。
