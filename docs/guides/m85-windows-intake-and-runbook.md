# M8.5 Windows 端接收与续行手册（Station C Windows x64 → Station D VMware Aunix x64 → Station E 交回）

2026-12-28 · [M8.5 总路线图](../design/strategy/v06-m85-delivery-roadmap.md) · [M8.5 平台分工](../design/strategy/v06-m4-m13-platforms.md#m85) · [Station A 签收清单](m85-station-a-signoff-and-handoff.md) · [Station B KVM 实测报告](m85-station-b-kvm-verification.md) · [C/D 交接清单与 E 沙箱预演报告](m85-windows-cd-handoff-and-e-rehearsal.md) · [OS 仓 M8.5 交付路线](../../../auto-os/docs/design/strategy/aace-m85-delivery.md)

> **本手册用途**：供您在 **Windows x64** 开发机上直接拉取 Spark 端已推送的 M8.5 冻结候选，按顺序完成 **Station C（Windows x64）** 与 **Station D（Windows 上 VMware Aunix x64）**，并产出可通过反代签门禁（[m85_cd_windows_handoff.py](../../scripts/m85_cd_windows_handoff.py)）验证的两份收据，回交后执行 **Station E 四站双轨联合签收（`v0.6-M8.5`）**。**按 2026-12-29 用户裁定，M8.5-E 保留 RACE 默认与双轨并行，不删 RACE 及 5 份盘上手写语法源码**；`PLAN-1524` 预演的默认切换与物理退役规程后置至 M9+（库级、`AA2R` 与真实应用齐平后）或 v0.6 最终收官阶段里程碑。
>
> **PLAN-1526 在验，Windows 收据尚未签发。** 本手册说明如何接收 Spark 的冻结材料，在 Windows x64 执行 Station C，并在通过后移交给 VMware Aunix x64 的 Station D。

---

## 1. Spark 端已完成与已冻结边界（无需在 Windows 重复）

Spark Linux ARM64 侧已完成并归档全部 5 案（全部首轮独立复审 `pass`，86/86 快速门禁全绿）：
- **M8.5-A（`PLAN-1517` / `1518` / `1519`）**：双轨显式选择器与 8 步往返切轨零串扰、14 项同源同预算三后端双轨矩阵（`0 UNRESOLVED_DIFF / 0 FAIL / 0 false_accepts`）、CLI/SDK/安装升级/IDE/LSP/UI-AGE 与 6 款首发代表应用（`counter=32, notes=47, explorer=53, launcher=61, autoterm=74, settings=88`）双轨 6/6 `EXACT_MATCH`、冻结 30 文件 ARM64 应用包。
- **M8.5-B（`PLAN-1523`）**：免 `sudo` 私有 `qemu-system-aarch64 8.2.2` + 真实 `/dev/kvm` QMP 探针 + 3 轮 KVM ARM64 来宾启动（`cold` / `reopen` / `fresh`），无 `rustc` 来宾内 6×3=18 项 AACE 应用（`AAC`/`AA2R`/`AAV` 全 `LIVE_ALLOCS=0`）与持久化/原子升级/1B 坏包拒控/回退/FIFO 服务断连重连全通，OS-112 10 项 AV 排除在执行层全部重核通过（完整 COSMIC Wayland 桌面视觉交互边界诚实留列并由 Station D 补齐）。
- **M8.5-CDE（`PLAN-1524`）**：防代签 C/D 交接门禁 + **Station E 独立临时沙箱全流程实证**（默认切 `Auto` + 显式 `--ace-impl=rust` 回退 + 物理删除 5 份盘上手写语法源码后重编实跑 5 命令与 6 应用全通 + 缺件/1B 篡改 fail-closed），同时保证主线 `master` 保持 **RACE 默认**且 5/5 手写源码零改动。

---

## 2. Windows 接收与制备

**PLAN-1526 正在验证，Station C 尚未签发。** Windows 保持 RACE 默认，AACE 通过显式选择启用。实机修复后要向 Spark 取回同一冻结版本的清单与上游收据。旧版材料只供定位。Windows 不生成 Spark 清单，不启动 WSL、Linux 用例或 Aunix。

### 2.1 核对工作树和交接材料

在已有的 Windows x64 MSVC 专树中用 PowerShell 7.4+、Python 3.11+ 和已安装的离线 Rust 工具链执行。以下路径对应 PLAN-1526。复验时给整轮指定新的空输出目录，仍须位于该计划的仓外材料目录中。输入目录采用原始文件，禁止覆盖已有证据或创建链接。

~~~powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$Lang = 'D:/autostack/.wt/lang-1526/auto-lang'
Set-Location -LiteralPath $Lang
$ParserRoot = (Resolve-Path ../auto-parser).Path
$UIRoot = (Resolve-Path ../auto-ui).Path
$P = 'D:/autostack/plan-artifacts/plan-1526'
$Win = 'x86_64-pc-windows-msvc'
$Sha = (git rev-parse HEAD).Trim()
$Handoff = "$P/m85-cd/windows-cd-handoff-manifest.json"
$CReceipt = "$P/station-c/station-c-windows-receipt.json"
$Bundle = "$P/x64-app-bundle"
$Seed = "$P/windows-seed"
$Cold = "$P/path2"
$Race = "$P/frozen-race"
$Stages = "$P/fs"
$WinSdk = "$P/sdkwork/sdk1"
$G = "$P/gen1-r1"
$D = "$P/target/debug"
$EX = "$D/examples"
$Cli = "$EX/m8-aace-cli.exe"
function Get-ContentDigest([string]$File) {
    (Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash.ToLowerInvariant()
}
New-Item -ItemType Directory -Force -Path "$P/tmp","$P/station-c","$P/sdkwork" | Out-Null
$env:AUTO_PLAN_ARTIFACTS = $P
$env:AUTO_LANG_ROOT = $Lang
$env:CARGO_TARGET_DIR = "$P/target"
$env:TEMP = $env:TMP = $env:TMPDIR = "$P/tmp"
$env:CARGO_NET_OFFLINE = 'true'
$env:CARGO_BUILD_JOBS = '4'
$env:RUSTC_WRAPPER = ''
$env:RUST_MIN_STACK = '16777216'
$env:AUTO_ACE_IMPL = $null
rustc -vV
git status -sb
git -C $ParserRoot rev-parse HEAD
git -C $UIRoot rev-parse HEAD
git rev-parse --verify 'v0.6-M7^{commit}'
python -B scripts/m85_cd_windows_handoff.py --validate-handoff $Handoff
$handoffData = Get-Content -LiteralPath $Handoff -Raw | ConvertFrom-Json
foreach ($entry in $handoffData.spark_upstream_receipts.PSObject.Properties.Value) {
    $copy = Join-Path "$P/spark" ([IO.Path]::GetFileName($entry.path))
    if ((Get-ContentDigest $copy) -ne $entry.sha256) { throw "upstream digest mismatch $copy" }
}
python -B scripts/test_m85_cde_readiness.py
python -B scripts/test_m85_dual_track_gate.py
python -B scripts/aace-module-dependencies.py --check --check-m8-isolation
~~~

正式签收须核验清单中的 `cross_repo_freeze`、全部仓与补充仓的实际提交、已批准的标签和五份手写语法源身份。Parser 的旧锁 `d167ed8` 缺少 `ace-native → rustix`，本轮使用 `ec94e23`。旧清单、修改中的工作树或缺上游收据只能用于联调。检查失败保留命令、原始输出、耗时和首次失败，不能将零用例、条件排除或环境重跑合并为通过。若基线测试需要 `$HOME/autostack/plan-artifacts/plan-1517/m85-a1/a1-isolation-receipt.json`，仅对测试进程把 `USERPROFILE` 指向 `$P/home` 并在对应层级放已核摘要的副本，随后还原。

### 2.2 主机制备

先分开制备编译器、桥、运行库和样例。以下命令中的选项属于相应包或示例。执行测试前按 [固定组](../../scripts/test-groups.toml) 选择受影响例及必要消费者，维持原预算、平台条件和 ignored 分类。

~~~powershell
$env:ACE_FIXED_TEST_RUNTIME_MODE = 'prepare-debug'
$env:ACE_AAC_COLLECTIONS_LIB = "$P/target/runtime-release/ace_collections_runtime.lib"
$env:ACE_AAC_TEXT_LIB = $env:ACE_TEXT_RUNTIME_LIB = "$P/target/runtime-release/ac_text_runtime.lib"
$env:ACE_AAC_SCHED_LIB = "$P/target/runtime-release/ac_sched_runtime.lib"
$env:ACE_AAC1053_BRIDGE = "$D/ace-aac-bridge.exe"
$env:ACE_AAC1053_WORKER = "$D/gen1-worker.exe"
$env:AAC1053_GEN1_DIR = $G
$env:AAC1046_NATIVE_DIR = "$P/native-r1"
$env:AV_SCALAR_FIXTURES = "$P/dll"
$env:ACE_PREPARE_GEN1_COMPILE_ONLY = $null
cargo build --locked --offline --profile runtime-release -p ace-collections-runtime -p ace-text-runtime -p ace-sched-runtime -p ace-typed-entry-runtime
cargo build --locked --offline -p ace-aac-gen1-conformance -p ace-aac-bridge --bin gen-next --bin gen1-worker --bin prepare-gen1 --bin ace-aac-bridge --bin emit-linux-amd64
cargo build --locked --offline -p ace-aac-syntax-conformance --features portable-frontend,m4-generated-driver --bin prepare-native --example m4-checked-events --example m4-generated-replay --example m5-dialect-rebuild --example m5-project-session --example prepare_m7_frontend_closures
cargo build --locked --offline -p auto-lang-ace-host --example m8-aace-cli
cargo build --locked --offline -p ace-av --features test-toolchain --example prepare_1398
cargo build --locked --offline -p ace-a2x-rust --example prepare_m7_aa2r_closure
$GenNextPin = Get-ContentDigest "$D/gen-next.exe"
& "$D/prepare-gen1.exe" --mode release --cold $G
& "$D/prepare-native.exe" $env:AAC1046_NATIVE_DIR
& "$EX/m4-checked-events.exe" prepare --gen1 $G --out "$P/m4ce-r1"
& "$EX/prepare_1398.exe" "$P/dll" $Win
& "$D/gen-next.exe" --build-generator --target windows-x64-msvc $G $ParserRoot "$P/win-gen" 900
& "$EX/prepare_m7_aa2r_closure.exe" --hirs-only "$P/win-hirs"
@'
from pathlib import Path
import os, sys
sys.path.insert(0, "scripts")
from m8_b2_apps_host_verify import SPARK_APP_SPECS
for name, spec in SPARK_APP_SPECS.items():
    src = Path(os.environ["AUTO_PLAN_ARTIFACTS"]) / "apps" / name / "src"
    src.mkdir(parents=True, exist_ok=True)
    for filename, text in spec["files"].items():
        path = src / filename
        if path.exists():
            if path.read_bytes() != text.encode(): raise ValueError(str(path))
        else:
            path.write_bytes(text.encode())
'@ | python -B -
~~~

### 2.3 零 Auto 种子、历史 RACE 及 Windows SDK

从已批准材料设置 `$Bootstrap`、`$BootstrapPin`（已有 AA2R 制备器及分发 SHA-256）、`$Previous`、`$PreviousPin`（上一版独立 ACE 编译器及其分发 SHA-256）。不要把当前 Gen1 或另一路种子当作上一版。以下制备端记录摘要，跨目录重放时从独立留存的记录取回对应摘要。零种子 build 使用 `cargo build --offline --locked --release`，验证阶段不再依赖制备器。

~~~powershell
if ((Get-ContentDigest $Bootstrap) -ne $BootstrapPin -or (Get-ContentDigest $Previous) -ne $PreviousPin) { throw 'unexpected producer' }
python -B scripts/m85_windows_seed.py prepare --inputs "$P/win-hirs" --bootstrap $Bootstrap --bootstrap-sha256 $BootstrapPin --seed $Seed
$SeedPin = Get-ContentDigest "$Seed/snapshot.json"
python -B scripts/m85_windows_seed.py build --seed $Seed --digest $SeedPin --out $Cold
python -B scripts/m85_windows_seed.py verify --seed $Seed --digest $SeedPin --out $Cold
python -B scripts/m85_frozen_race.py --stage all --out $Race
$RacePin = Get-ContentDigest "$Race/frozen-race.json"
python -B scripts/m85_frozen_stages.py --frozen-race $Race --race-digest $RacePin --out $Stages --stage all
$PromotionPin = Get-ContentDigest "$Stages/promotions.json"
python -B scripts/m85_frozen_stages.py --frozen-race $Race --race-digest $RacePin --out $Stages --stage verify --digest $PromotionPin
~~~

冻结 `v0.6-M7` 的原始源及工具须保持不变。过渡步骤独立核手写前端的 `S_step1` 与生成前端的第二阶段，过渡源固定在 `1215538eac`，两步均保留 `Str/str` 变量比较烟测。最终三路均以本轮候选源重建。若分步执行，两阶段分别用 `--stage step1` 和 `--stage step2`，再用 `--stage seal` 汇总。

为 SDK 单独制备发布桥及运行库，路径映射同时覆盖正反斜杠。四件恢复工具从已核对的零种子输出取得。保持 SDK 和消费目录彼此分离。

~~~powershell
$SdkTarget = "$P/sdkwork/target"
$flags = @('-Cdebuginfo=0','-Clink-arg=/DEBUG:NONE','-Clink-arg=/STACK:33554432','-Clink-arg=/timestamp:0')
foreach ($pair in @(@('D:\autostack','/workspace'),@($HOME,'/home/build'))) {
    foreach ($src in @($pair[0],$pair[0].Replace('\','/'))) { $flags += "--remap-path-prefix=$src=$($pair[1])" }
}
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
try {
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    cargo build --offline --locked --target-dir $SdkTarget --profile runtime-release -p ace-collections-runtime -p ace-text-runtime
    cargo build --offline --locked --target-dir $SdkTarget --release -p ace-aac-bridge --bin ace-aac-bridge
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags
}
$Recovered = "$Cold/target/release"
python -B scripts/m8_sdk_package.py --target $Win --build-sdk --out $WinSdk --aac "$Recovered/aac_recovered.exe" --aav "$Recovered/aav_recovered.exe" --aa2r "$Recovered/aa2r_recovered.exe" --auto-parser-auto "$Recovered/autoparser_recovered.exe" --bridge "$SdkTarget/release/ace-aac-bridge.exe" --runtime-dir "$SdkTarget/runtime-release"
python -B scripts/m8_sdk_package.py --target $Win --validate-sdk $WinSdk
~~~

## 3. Station C 实跑与签收条件

清单编号用于对账。按依赖制备后执行各项，同一轮已经完成的命令直接核对原始日志，不要再次写入同一输出。`C-11` 可先制备，`C-02` 要使用其中同架构 ELF 作负控。以下命令均从语言专树执行。

### C-01 与 C-02　实现选择、四条编译路径与 PE

~~~powershell
cargo test --offline --locked -p auto-host-runtime --lib -- ace_impl aace_cli
& $Cli --sdk-root "$P/missing" --cache-dir "$P/aace-cache" --race-cache-dir "$P/race-cache" check --project "$P/apps/counter/src"
& $Cli --ace-impl=auto --sdk-root $WinSdk --cache-dir "$P/aace-cache" --race-cache-dir "$P/race-cache" check --project "$P/apps/counter/src"
foreach ($app in 'counter','notes','explorer','launcher','autoterm','settings') {
    $src = "$P/apps/$app/src"
    $opts = @('--ace-impl=auto','--sdk-root',$WinSdk,'--cache-dir',"$P/aace-cache",'--race-cache-dir',"$P/race-cache")
    & $Cli @opts check --project $src
    & $Cli @opts run --project $src
    & $Cli @opts build --project $src --out "$P/station-c/$app.exe" --verify-run
    & $Cli @opts emit-rust --project $src --out-dir "$P/station-c/$app-rust" --cargo-build-and-run
}
cargo test --offline --locked -p ace-abi --test conformance -- --test-threads=1 win64 ffi_1b_wide_scalars_1304 ffi_2a_repr_c_struct_enum_1306
python -B scripts/test_m8_sdk_package.py TestM8SdkPackage.test_windows_pe_and_coff_require_real_target_and_valid_layout TestM8SdkPackage.test_guest_elf_and_archives_cannot_be_used_for_windows_or_spark
python -B -c "import sys,pathlib; sys.path.insert(0,'scripts'); import m8_sdk_package as sdk; read=pathlib.Path.read_bytes; pe,elf=map(pathlib.Path,sys.argv[1:]); sys.exit(0 if sdk.inspect_pe_x64(read(pe)).get('valid') and sdk.inspect_pe_x64(read(elf)).get('code')=='aace.sdk/wrong-target' else 1)" "$P/station-c/counter.exe" "$Bundle/apps/counter/counter.aac.elf"
~~~

省略选择器时核 `origin=default_omitted`、`sdk_probed=false` 和 `aace_invocations=0`。显式 `--ace-impl=rust` 走 RACE。显式 `--ace-impl=auto` 与单设 `AUTO_ACE_IMPL=auto` 的 HIR 及缓存键应一致，`race_invocations` 和 `project_rs_invocations` 均为 0。检查冲突选择器、缺 SDK、错目标和两轨缓存重合在调用前拒绝。

独立取值按循环顺序为 **32、47、53、61、74、88**。逐例另核 RACE Direct AC、A2R、AAC、AA2R 和 AAV，记录源摘要、返回值、PE32+ AMD64 `0x8664`、导入/导出和拒控错误码。上述显式 CLI 覆盖 AACE 路径，RACE 两条编译路径需保留其实际生产入口的输出。C-11 的静态检查先确认负控输入确为 `EM_X86_64`，Windows 只把它交给格式准入检查。

### C-03　Boot、Compiler 固定点及三路恢复

按 PLAN-1143 的 T-OPT-2 使用 `runtime-release` 静态库。Gen1 的 `--mode release` 只选择编译路径，不能替代这些库的构建配置。保留原 4200 秒编译预算。制备后留存工具摘要和输入清单。复验时从冻结记录恢复 $GenNextPin 及其余各项摘要，保持相同的候选提交、原生服务和 ACE_AAC_COLLECTIONS_LIB。两次调用共用下列输入，第二次只读已有证据，调用已核摘要的 gen-next.exe --blake3 重算摘要，不重新生成。下例使用串行，资源充足时可选 `--path-jobs 3`，仍逐一路径核实全部四次生成。

~~~powershell
if ((Get-ContentDigest "$D/gen-next.exe") -ne $GenNextPin) { throw 'changed gen-next' }
python -B scripts/m7_bootstrap_verify.py --target $Win --gen-next "$D/gen-next.exe" --gen1 $G --out "$P/bootstrap-r1"
$RecoveryInputs = @(
    '--platform', 'windows-x64', '--gen-next', "$D/gen-next.exe", '--gen-next-sha256', $GenNextPin, '--gen1', $G
    '--previous-ace', $Previous, '--previous-ace-sha256', $PreviousPin, '--seed-snapshot', $Seed
    '--seed-digest', $SeedPin, '--zero-build', $Cold, '--frozen-race', $Race, '--race-digest', $RacePin
    '--promotions', $Stages, '--promotion-digest', $PromotionPin
)
python -B scripts/m8_c1_three_path_recovery.py @RecoveryInputs --run --path-jobs 1 --out "$P/win-c1"
python -B scripts/m8_c1_three_path_recovery.py @RecoveryInputs --validate-receipt "$P/win-c1/three-path-recovery.json"
~~~

分别核 `gen2-compiler`、`gen3-compiler` 和两代 Boot 的原始 PE 与 `s.abc` 摘要、父编译器身份、生成前端、编译烟测和 Boot 独立返回值。三条恢复路径各有独立父输入与目录，核对收敛到同版候选。子命令退出码、超时、被拒的旧清单和错模式/错目标必须单列。

### C-04　M4 受检事件、路径与诊断

~~~powershell
$env:M4_GENERATED_REPLAY_ROOT = "$P/generated-replay"
New-Item -ItemType Directory -Path $env:M4_GENERATED_REPLAY_ROOT | Out-Null
foreach ($mode in 'native-generated','native-handwritten','generated') {
    $configs = @('scalar','auto')
    if ($mode -eq 'native-generated') { $configs += @('age-h0','age-component') }
    foreach ($config in $configs) {
        & "$EX/m4-generated-replay.exe" "prepare-$mode" $config "$P/generated-replay/$mode-$config"
    }
}
$env:M4_INCREMENTAL_REPLAY_ROOT = "$P/generated-replay/incremental"
& "$EX/m4-generated-replay.exe" prepare-native-incremental all $env:M4_INCREMENTAL_REPLAY_ROOT
$env:ACE_FIXED_TEST_RUNTIME_MODE = 'run-debug'
cargo test --offline --locked -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend -- --test-threads=1 m4::checked_events::
cargo test --offline --locked -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend -- --test-threads=1 --skip m4::checked_events:: --skip ::performance::
cargo test --offline --locked --manifest-path ../auto-ui/Cargo.toml -p auto-lsp --test lsp_cli_roundtrip_971 -- --test-threads=1
~~~

核实 `checked_events` 12/12、`lsp_cli_roundtrip_971` 真实子进程、中文 CRLF、列号与 UTF-16 范围、Windows 路径、有效和错误输入，保持 1425/1437 静态库拒控。补跑对应 `conformance`、前端和增量固定组的 Windows 适用集。不得把筛选为零用例或缺少生产者的默认分支计为通过。

### C-05　SDK 迁移和方言插件

~~~powershell
function Test-WindowsDialectUpgrade {
    $tool = "$EX/m5-dialect-rebuild.exe"
    $root = "$P/sdkwork/dial"
    $inputs = "$root/inputs"
    $install = "$root/installed"
    & $tool stage-inputs --repo-root $Lang --out $inputs
    $versions = [ordered]@{v1='group1-base-scalar'; v2='group1-ext-auto'}
    foreach ($v in $versions.Keys) {
        $trusted = "$inputs/manifests/$($versions[$v]).json"
        & $tool rebuild --inputs $inputs --manifest $trusted --out "$root/rebuilt-$v"
        & $tool install --rebuilt "$root/rebuilt-$v" --install-root $install --version $v
        & $tool switch --install-root $install --version $v --trusted $trusted
        foreach ($attempt in 1..2) {
            & $tool parse --install-root $install --trusted $trusted --source "$inputs/samples/legal.at" --cache "$root/cache"
        }
    }
    & $tool rollback --install-root $install --version v1 --trusted "$inputs/manifests/group1-base-scalar.json"
    & $tool parse --install-root $install --trusted "$inputs/manifests/group1-base-scalar.json" --source "$inputs/samples/legal.at" --cache "$root/cache"
}
python -B scripts/m8_sdk_package.py --target $Win --verify-relocated --sdk $WinSdk --cli $Cli --workdir "$P/sdkwork/consumer2"
python -B scripts/test_m8_sdk_package.py
Test-WindowsDialectUpgrade
~~~

在仓外干净目录核验缓存未命中、重开命中、升级换键和回退恢复原语法树。另对独立安装副本篡改 1 字节 `plugin.apg`，检查 `ERR_BAD_APG_CHECKSUM`、活动指针和用户数据不变。核拒绝未声明依赖、错误宿主与错架构工具，确认 SDK 无链接或开发机绝对路径。

### C-06　Win64 ABI、DLL、回调与取消

~~~powershell
cargo test --offline --locked -p ace-abi --test conformance -- --test-threads=1 ffi_3a_general_callback_1309 ffi_3b_slice_async_parity_1310 win64 CancelScope cancel_scope
cargo test --offline --locked -p ace-av --test conformance -- --test-threads=1 sync_cancel_1230::sync_cancel_1230_v01_
cargo test --offline --locked -p ace-av --features test-toolchain --test plan1398_dynamic_scalar --test p1007_foreign_views --test p1007_event_ports --test p1007_event_provider_threads -- --test-threads=1 --skip process_abi_matches_native
cargo test --offline --locked -p auto-lang-ace-host --test m6_inprocess_service -- --test-threads=1
~~~

`process_abi_matches_native` 同时覆盖 Linux 目标，按宿主裁定排除并单列。保留 Win64 宽标量、结构体、浮点、导出函数动态加载、回调重入、取消晚到、Drop 和清理记录，核 `live_instances=0`、`live_owned_bytes=0`。

### C-07　种子、Parser-022、前端及 1143 台账

`2.3` 已执行的 `m85_windows_seed.py verify` 须核 `recovery.json`、四个恢复产物和 120 份重生成文件。结合 C-03 的双固定点，核对纯 Auto 生成器的 5/5 及 40/40 逐字节结果。Parser 的制备例会创建自己的 `manifest.json`，不能直接把单个生成器改名冒用。

~~~powershell
$parserBin = "$P/plan022-gen-bin"
$env:AUTO_M7_CLOSURES_DIR = "$P/m7-closures"
Push-Location $ParserRoot
try {
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER = 'rust-lld.exe'
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = '-C link-arg=/STACK:33554432'
    cargo build --offline --locked -p auto-parser-dialect --example prepare_plan022_generator
    & "$EX/prepare_plan022_generator.exe" --out $parserBin
    $env:AUTO_PARSER_AUTO_NATIVE_BIN = "$parserBin/auto-parser-auto-native.exe"
    if (-not (Test-Path -LiteralPath $env:AUTO_PARSER_AUTO_NATIVE_BIN)) {
        Copy-Item -LiteralPath "$parserBin/auto-parser-auto-native" -Destination $env:AUTO_PARSER_AUTO_NATIVE_BIN
    }
    cargo test --offline --locked -p auto-parser-dialect --test plan022_pure_auto_generator -- --test-threads=1
} finally {
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER = $null
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = $null
    Pop-Location
}
& "$EX/prepare_m7_frontend_closures.exe" --out $env:AUTO_M7_CLOSURES_DIR
cargo test --offline --locked -p ace-aac-syntax-conformance --test m7_generated_frontend_default -- --test-threads=1
cargo test --offline --locked -p ace-aac-gen1-conformance --test certification -- cert_v04_ledger cert_manifest_and_ledger
~~~

对 Windows 生成器逐个核对实际 PE、清单、输入源和逐字节结果。`certification` 的台账拒控只验证核账逻辑。另须按 1143 的 116 项原始身份逐例核当前去向、历史证据及本轮实际执行结果。Spark 专用 `m7_aav_full_diff` 等不可作为 Windows 证据。

### C-08 与 C-09　安装升级、回退和会话清理

~~~powershell
python -B scripts/m8_b3_install_upgrade_verify.py --run --target $Win --sdk $WinSdk --cli $Cli --out "$P/sdkwork/b32"
python -B scripts/test_m8_b3_install_upgrade_verify.py
cargo test --offline --locked -p ace-aac-incremental-conformance --test session_restore --no-run
foreach ($round in 1..10) { cargo test --offline --locked -p ace-aac-incremental-conformance --test session_restore -- --test-threads=1 --nocapture; if ($LASTEXITCODE) { throw "session_restore round $round failed" } }
~~~

B3 核冷装、升级、UTF-8 用户数据 SHA-256、坏包激活前拒控和显式回退。对照 `tests/incremental/tests/session_restore.rs` 的原 476 与 944 行，分别追踪 `real_restore_gate_refuses_checksum_other_frontend_and_switches` 和 `strict_restore_cold_failure_preserves_session_and_rejects_residue_then_edits_to_4`。记录各轮回收与重开，`journal.db` 无残留、0 次 OS error 32 方可确认。

### C-10　真实 Windows 桌面、组件与 IDE

UI-298 已提供显式 AACE 相机入口。本轮 UI 基准为 `96fa0d27b24f7e8576779241d3edcab74831af14`。先在未设置 UI 启用变量的环境覆盖默认分支，再接入同版 M4CE 和 M5PS。分别记录默认、显式和拒控结果。只检查 UI 计划的归档状态不能替代本轮双轨验收。

~~~powershell
git -C ../auto-ui rev-parse HEAD
cargo build --offline --locked --manifest-path ../auto-ui/Cargo.toml -p auto-ui-runtime --features age-renderqueue --example age_renderqueue --test plan169_age_renderqueue
cargo test --offline --locked --manifest-path ../auto-ui/Cargo.toml -p auto-lsp --test lsp_cli_roundtrip_971 --test lsp_ace_diagnostics_971 --test integration_test --test lsp_protocol_test -- --test-threads=1
cargo test --offline --locked --manifest-path ../auto-ui/Cargo.toml -p age-ace-session --test s1 --test s3 --test s4 --test legacy_ui_events_and_lifecycle_1297 --test legacy_ui_reload_and_diagnostics_1297 --test legacy_ui_state_and_views_1297 -- --test-threads=1
cargo test --offline --locked --manifest-path ../auto-ui/Cargo.toml -p auto-ui-tools --test m4_aace_component_event_arguments --test m6_aace_component_session -- --test-threads=1 default_
$env:M4CE_TOOL = "$EX/m4-checked-events.exe"
$env:M4CE_GEN1 = $env:M4CE_GEN1_DIR = $G
$env:M4CE_IDENTITY = "$P/m4ce-r1"
$env:M4CE_AGE_SAMPLE = "$Lang/tests/aac-syntax/examples/m4-checked-events/samples/age-counter/main.at"
$env:LANG_TREE = $Lang
$env:M5PS_TOOL = "$EX/m5-project-session.exe"
$env:M5PS_COMPONENT_FRONTEND = "$P/sdkwork/frontend-component"
$env:M5PS_PACKAGE_FRONTEND = "$P/sdkwork/frontend-package"
$env:M4_EVENTS_HARNESS = "$P/sdkwork"
& $env:M5PS_TOOL prepare --out $env:M5PS_COMPONENT_FRONTEND --config rules-age-component-v1
& $env:M5PS_TOOL prepare --out $env:M5PS_PACKAGE_FRONTEND --config rules-age-package-v1
rustc --edition 2021 --crate-name auto_ui_runtime --crate-type rlib "$UIRoot/crates/auto-ui-tools/tests/m4_aace_component_event_arguments/harness/lib.rs" -o "$P/sdkwork/libauto_ui_runtime.rlib"
$env:AUTO_UI_M4_AACE = $env:M4_AACE_EVENTS = $env:M6_AACE_UI = '1'
# UI-298 起由 Rust 在临时目录内优先硬链接、失败时复制。保留系统原有 PATH。
cargo test --offline --locked --manifest-path ../auto-ui/Cargo.toml -p age-ace-session --test m4_aace_checked_events --test m6_aace_age_session -- --test-threads=1 --nocapture
cargo test --offline --locked --manifest-path ../auto-ui/Cargo.toml -p auto-ui-tools --test m4_aace_component_event_arguments --test m6_aace_component_session -- --test-threads=1 --nocapture
cargo test --offline --locked --manifest-path ../auto-ui/Cargo.toml -p auto-ui-runtime --features age-renderqueue --test plan169_age_renderqueue -- --test-threads=1
cargo test --offline --locked -p auto-ape --lib --tests
~~~

在已解锁的 Windows 图形会话分别运行默认 RACE 和显式 AACE。每轨使用新目录和新管道名，依次核实首帧、有效输入、相机移动、断连、重连和关窗回收。切换轨道时在两个终端同步改动 `$track` 和 `$runId`。两端均须先设置本节变量并切到 UI 专树。direct 独立运行，随后在两个终端分别执行 host 和 client。AACE 参数只传给 direct 和 client。

~~~powershell
$scene = "$UIRoot/crates/autographics-auto-driver/tests/fixtures/plan169/camera.at"
$track = 'race' # 第二轮改为 'auto'
$runId = '01'
$pipe = "p1526-$track-$runId"
$out = "$P/sdkwork/$pipe"
$directArgs = @()
$clientArgs = @()
if ($track -eq 'auto') {
    $common = @('--ace-impl=auto', '--aace-tool', $env:M4CE_TOOL, '--aace-gen1', $G, '--aace-identity', $env:M4CE_IDENTITY)
    $directArgs = $common + @('--aace-state-root', "$out/direct/m4ce")
    $clientArgs = $common + @('--aace-state-root', "$out/rq/m4ce")
}
Push-Location -LiteralPath $UIRoot
& "$EX/age_renderqueue.exe" direct $scene "$out/direct" @directArgs
# 终端一
& "$EX/age_renderqueue.exe" host $pipe "$out/rq"
# 终端二
& "$EX/age_renderqueue.exe" client $scene "$out/rq" $pipe @clientArgs
# 关窗退出后在两个终端各执行一次
Pop-Location
~~~

核对 `application-*.json` 的进程与输入身份。AACE 须有 `event_backend="aace-checked/ace-av"` 和 `m4ce_witness=true`，点击后事件数从 0 变为 1，核实相机和画面变化。逐像素比对 direct 与 rq、两轨同场景输出，另测丢输入和保持相机的对照。向本轮窗口直接投递 WM 消息可定位故障，单独记录原生输入结果。分别在独立的 Gen1 副本更改包指纹、前端模式和制备收据，均须在生成首帧前拒绝，保留原件。

IDE 用真实 `auto-lsp` 标准输入输出协议核默认诊断、hover、跳转、改动与断连。再用 `m5-project-session.exe prepare --out "$P/m5ps" --config rules-v1` 预制前端，向第二个 LSP 进程设置前缀 `AUTO_LSP_M5_PROJECT_SESSION_` 的 `TOOL`、`FRONTEND`、`IDENTITY`、`CONFIG`、`SNAP_ROOT`，依次取 `$env:M5PS_TOOL`、`$P/m5ps`、其 `IDENTITY` 文件内的 64 位摘要、`rules-v1` 和独立快照目录。核显式请求命中 AACE、诊断范围、会话连续性和退出资源归零。呈现帧、无界面组件测试或 LSP 证据均不能单独证明真实窗口走了 AACE。

### C-11　制备 AMD64 交接树

确认已安装 GNU 和 musl 两个 x86_64 Linux Rust 目标及 Zig。Windows 仅交叉制备和静态核验。需干净且提交固定的语言专树、已核收的原始 Spark 六应用清单、Windows SDK 和已锁定源码的零种子。完整树只交付一份，SDK 在 `$Bundle/sdk`，共用 `sdk/bin/aav`。

~~~powershell
rustup target list --installed
zig version
python -B scripts/prepare_x64_station_d_bundle.py --work-dir "$P/xw" --seed-workspace "$Seed/workspace" --seed-manifest-sha256 $SeedPin --station-a-manifest "$P/spark/bundle-manifest.json" --windows-sdk $WinSdk --cli $Cli --emitter "$D/emit-linux-amd64.exe" --expected-commit $Sha --out $Bundle
$BundlePin = Get-ContentDigest "$Bundle/bundle-manifest.json"
python -B scripts/verify_elf_bundle.py --machine EM_X86_64 --expected-commit $Sha --expected-sha256 $BundlePin $Bundle
~~~

逐项核六组同源 `.at`、已检查的 `.abc`、AAC 和 AA2R 两类 ELF、静态 aav、离线 SDK、文件清单与 SHA-256。所有镜像应为 `EM_X86_64=62`，无 PE、ARM64、链接、开发机路径或运行时搜索路径污染。记录 GNU 解释器、动态依赖和 GLIBC 版本需求。实际动态库解析和运行结果留给 Station D，不能在 Windows 代签。

### C-12　证据与收据门禁

**当前没有签发通过收据。** 仅在全部判据有同版实测证据后创建 `$CReceipt`。归档摘要记录各命令退出码、实际用例数、首次失败、条件排除、回放及原始证据定位。任何必验项缺失或未决差异均阻止签收。

| 字段 | 收据要求 |
|---|---|
| `schema`、`station` | `m85.station-c-windows-receipt/1`、`M8.5-C` |
| `host_os`、`host_arch`、`target_triple` | `windows`、`x86_64`、`x86_64-pc-windows-msvc` |
| `auto_lang_commit` | 实测 40 位提交，与同版交接清单、AMD64 清单一致 |
| `default_product_impl` | `RACE` |
| `unresolved_diff`、`silent_fallbacks` | 均为数字 0 |
| `session_restore_os_error_32_verified`、`passed` | 均须由实测支持布尔值 `true` |
| `checklist_results` | `C-01` 至 `C-12` 各自包含 `status=PASSED` 和非空 `evidence`，可追溯到对应实测 |
| `linux_amd64_handoff_manifest_sha256` 与 `checklist_results.C-11.manifest_sha256` | 两处均为 `$Bundle/bundle-manifest.json` 的同一 64 位小写 SHA-256，即 `$BundlePin` |

~~~powershell
python -B scripts/m85_cd_windows_handoff.py --validate-handoff $Handoff
python -B scripts/m85_cd_windows_handoff.py --validate-c-receipt $CReceipt --handoff $Handoff --bundle $Bundle
~~~

必须同时交入 `--handoff` 和 `--bundle`，以检查同版提交、摘要及实际文件。校验器成功仍须复核各项实测。全部满足后通知用户开启 VMware Aunix x64，等待同版材料接收。

---

## 4. 第三步：执行 Station D（Windows 上 VMware Aunix x64 · `auto-os`）

> **前置条件**：仅当 Station C 全部通过并交付同版 Linux AMD64 目标制备清单与 6 应用组合（`C-11`）后启动 Station D。沿用 `auto-os` [OS-102](../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md) 的 VMware Aunix x64 验收入口。

### 4.1 Station D 必验 9 项（`D-01`～`D-09`）

| 编号 | 核验要点 | 通过判据 |
|---|---|---|
| `D-01` | VMware Aunix x64 干净快照冷启（`cold` / `reopen` / `fresh`） | `uname -m == x86_64`，每次独立 `boot_id` |
| `D-02` | 同源 AMD64 `EM_X86_64` ELF64、动态加载器、SysV ABI、实际动态库，且输入 ARM64 ELF 受控拒绝 | `readelf -lWd` 无宿主/Spark 路径，错架构 ELF 被拒 |
| `D-03` | M4–M6 Aunix x64 语料重放、离线无开发目录消费与 SysV AMD64 FFI | 0 隐式开发目录依赖，SysV FFI 回调/清理全通 |
| `D-04` | **已登录 Wayland 会话真实交互**（补齐 Parser-021 未验项及 Station B 图形边界） | 真实 COSMIC/Wayland 窗体渲染、键鼠输入、窗口事件、关窗回收实证 |
| `D-05` | 6 款首发代表应用（`counter`/`notes`/`explorer`/`launcher`/`autoterm`/`settings`）在 Aunix x64 COSMIC 桌面实跑（核 AAC / AAV / AA2R 适用路径） | 6/6 首帧、核心业务、重开与退出清理全通 |
| `D-06` | 系统服务强制断连、状态恢复与干净重连 | 断连后重连恢复业务状态，0 孤儿进程 |
| `D-07` | 原子升级保 UTF-8 用户数据、1B 坏包激活前拒控与显式回退 | 用户数据 SHA-256 逐字节一致，坏包不覆盖良品 |
| `D-08` | M7/M8 无开发目录、无 `rustc` 的 x64 发行包独立执行与故障恢复 | 纯运行态独立通过，0 RACE 回落 |
| `D-09` | 汇总同版实测与差额写入 `$P\station-d\station-d-vmware-receipt.json` 并过校验器 | `unresolved_diff = 0`、`silent_fallbacks = 0`、校验 0 违例 |

### 4.2 Station D 收据格式与验签命令

```json
{
  "schema": "m85.station-d-vmware-receipt/1",
  "station": "M8.5-D",
  "hypervisor": "vmware",
  "guest_os": "linux",
  "guest_arch": "x86_64",
  "target_triple": "x86_64-unknown-linux-gnu",
  "auto_lang_commit": "<与 Station C 完全一致的 40-hex auto-lang HEAD>",
  "default_product_impl": "RACE",
  "wayland_logged_in_interaction_verified": true,
  "unresolved_diff": 0,
  "silent_fallbacks": 0,
  "passed": true,
  "checklist_results": {
    "D-01": { "status": "PASSED", "evidence": "..." },
    "D-02": { "status": "PASSED", "evidence": "..." },
    "D-03": { "status": "PASSED", "evidence": "..." },
    "D-04": { "status": "PASSED", "evidence": "..." },
    "D-05": { "status": "PASSED", "evidence": "..." },
    "D-06": { "status": "PASSED", "evidence": "..." },
    "D-07": { "status": "PASSED", "evidence": "..." },
    "D-08": { "status": "PASSED", "evidence": "..." },
    "D-09": { "status": "PASSED", "evidence": "..." }
  }
}
```

验签命令：

```powershell
python -B scripts/m85_cd_windows_handoff.py --validate-d-receipt "$P\station-d\station-d-vmware-receipt.json"
```

---

## 5. 第四步：交回主线启动 Station E（四站双轨联合签收；正式切换与退役后置）

Station C 与 Station D 均通过且两份收据校验 0 违例后：
1. 若 Windows/VMware 实测期间有源仓修复，先合入 `master` 并推送，按 `v06-m4-m13-platforms.md#m85` 仅对受影响的站次复验同版提交（确保 A、B、C、D 绑定同一候选版本）；
2. 将验收报告（例如 `docs/reports/m85-station-c-windows.md`、`docs/reports/m85-station-d-vmware.md`）与两份已验 JSON 收据提交推送至 `origin/master`（或提交交接 PR）；
3. 切回 Spark（或联合执行）启动 **Station E 四站双轨联合签收**：
   - 校验 A + B + C + D 四站同版收据均通过；
   - 冻结兼容 RACE 恢复标签与双轨基线校验清单；
   - 运行主线单实例 `fixed-tests.py all` 里程碑回归 → 打标 **`v0.6-M8.5`** → **放行 M9（保持 RACE 默认、保持 RACE/AACE 双轨并行，不删 RACE 与 5 份盘上手写语法源码）**；
4. **后置的正式切换与退役规程**（已由 `PLAN-1524` 沙箱预演验证，仅在 **M9+ AACE 库级、`AA2R` 转 Rust 与真实应用 `auto-ui`/`auto-os`/`auto-edit` 齐平后** 或 **v0.6 最终收官阶段里程碑**获批准时执行）：
   - 切换生产默认 `AceImplChoice::Rust → AceImplChoice::Auto` 并接通 `auto-man` 与 `SVC-13` `CS-34..37`；
   - 验证回退后物理删除日常构建/源码中的旧 RACE 主体、`project.rs`、`ace-frontend-autoparser` 与 5 份盘上手写语法源码（勾选 `auto-parser` `Parser-022` `[x] T-06`）；
   - 干净重建复测并恢复 `ACE`/`AC`/`AV`/`A2R` 产品命名。
