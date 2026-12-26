# Gen1 的 debug 与 release 构建模式（PLAN-1449）

[PLAN-1449](../plans/archive/1449-m4-aace-gen1-build-modes.md) · [Design 78 §2.2](../design/78-v06-aace-and-product-architecture.md#m4-gen1) · [M4 第五批路线](../design/strategy/v06-m4-delivery-roadmap.md#gen1) · [服务边界 SD-01](../specs/auto-ac/aac-service-boundary.md#plan-1449-gen1-debug-与-release-构建模式真实消费与同源差分2026-12-24) · [1406 原路径](../plans/archive/1406-m35-spark-aac-native.md) · [1447 预制缓存](gen1-preparation-cache.md) · [1448 直接 AC 探针](gen1-direct-ac.md)

本标准适用于 Spark Linux ARM64（`aarch64-unknown-linux-gnu`）的 Gen1 编译入口制备与消费。只提供两种公开构建模式：`debug` 与 `release`。模式只选择 **Gen0 怎样生成 Gen1**，与产品实现选择（RACE/AACE）、前端配置和用户程序执行目标相互独立；制备清单分别记录这些轴，不把模式名称当作后端名称。

## 1. 两种模式

| 模式 | 实际生成路径 | 代码生成后端 | 用途 | 生成阶段工具 |
|---|---|---|---|---|
| `debug`（Spark 省略 `--mode` 时的默认） | 直接 AC → 受检 MIR → Cranelift → ARM64 ELF | `cranelift` | 日常原生开发与高频迭代；验证完整编译入口 | 不调用 A2R 或 rustc；使用 `ACE_LINUX_ELF_LINKER`（LLD）、运行库与内嵌 Cranelift |
| `release` | A2R → rustc/LLVM → 优化 ARM64 ELF | `rustc-llvm`（固定 `opt-level=3`） | 复杂输入、长语料及运行性能验证 | A2R 在进程内发射；调用本机 `rustc`、`cc`/`ld`（或 LLD） |

两种模式都保留 `-C debug-assertions=yes -C overflow-checks=yes`、既有前端/运行库预算、ABI、陷阱与资源约束。`release` 不开启 ThinLTO/PGO，也不使用 rustc Cranelift 实验；直接 AC → LLVM 留待将来在 `release` 内另行验证替换，本案不实现。

不提供 `fast`、`dev`、`baseline` 等模式。以原 1406 A2R 参数（不显式指定 `opt-level`）的冷建只保留在独立对照入口 `prepare-gen1-baseline`，其清单声明 `mode=baseline-a2r`、`comparison_only=true`；**不是公开模式、不能作为失败回退，所有正常消费者拒绝它**。

## 2. 前置与复建

在 Spark 专树根按 [1406 复建](../plans/archive/1406-m35-spark-aac-native.md) 准备运行库与工具；按 [1447 指南](gen1-preparation-cache.md) 建议，用独立 release 构建的制备器执行日常与计时（不改变仓库默认 Cargo profile）。

```bash
P=~/autostack/plan-artifacts/plan-<NNN>
mkdir -p "$P/tmp" "$P/tools"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=12
export ACE_LINUX_ELF_LINKER="$(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
export ACE_AAC_COLLECTIONS_LIB="$PWD/target/aarch64-unknown-linux-gnu/runtime-dev/libace_collections_runtime.a"
export ACE_PREPARE_GEN1_COMPILE_ONLY=1
cargo build --offline --locked --profile runtime-dev --target aarch64-unknown-linux-gnu \
  -p ace-collections-runtime -p ace-text-runtime -p ace-sched-runtime
cargo build --offline --locked -p ace-aac-bridge -p ace-aac-gen1-conformance \
  --bin ace-aac-bridge --bin gen1-worker --bin prepare-gen1 --bin prepare-gen1-baseline \
  --bin gen-next --bin aac-cert --bin probe-native-compile --bin abc-av-run
cargo build --offline --locked --release -p ace-aac-gen1-conformance \
  --bin prepare-gen1 --bin prepare-gen1-baseline
for f in ace-aac-bridge gen1-worker; do objcopy --strip-debug "target/debug/$f" "$P/tools/$f"; done
export ACE_AAC1053_BRIDGE="$P/tools/ace-aac-bridge" ACE_AAC1053_WORKER="$P/tools/gen1-worker"
```

`debug` 需要 `ACE_LINUX_ELF_LINKER`（绝对路径）；`release` 需要可用 `rustc` 与 `cc`。缺工具或工具不可执行直接报错，不换路。

## 3. 命令与默认行为

```bash
# Spark 省略 --mode 等同显式 debug；同缓存根、同输入可复用
(ulimit -s 32768 && target/release/prepare-gen1 --cache-dir "$P/cache" "$P/default")
(ulimit -s 32768 && target/release/prepare-gen1 --mode debug --cache-dir "$P/cache" "$P/debug")
# release：A2R -> rustc/LLVM，固定 opt-level=3
(ulimit -s 32768 && target/release/prepare-gen1 --mode release --cache-dir "$P/cache" "$P/release")
# 强制冷建：忽略命中并重建（调试模式没有 rustc 增量目录）
(ulimit -s 32768 && target/release/prepare-gen1 --mode debug --cold --cache-dir "$P/cache" "$P/debug-cold")
# 仅对照：1406 原 A2R 参数冷建（非公开模式，输出不被消费者接纳）
(ulimit -s 32768 && target/release/prepare-gen1-baseline "$P/baseline")
```

- 目录必须是**新的绝对路径**；输出目录不得位于缓存根内。每轮先写同父目录隐藏暂存，全部文件/清单/工具/收据就绪后一次 `rename`。
- `--mode` 只接受 `debug|release`；重复/冲突 `--mode`、未知模式、缺值、未知参数直接拒绝且不创建输出目录。
- `debug` 忽略 `ACE_PREPARE_GEN1_RUSTC_INCR`（收据 `notes` 记录忽略）并始终使用 `IncrementalPolicy::Disabled`；只有 `release` 使用缓存隔离的 rustc 增量目录，沿用 1447 的冲突校验规则。
- 非 Spark 的原单目录/legacy 行为保留；模式参数只允许 Spark compile-only 车道。

## 4. 清单、收据与缓存隔离

`compile.manifest` 为 `format=gen1-compile-manifest/3`，保留旧读取前缀并追加：

- 生效模式与真实后端：`mode=`、`compile_path=`（`direct-ac` / `a2r`）、`codegen_backend=`（`cranelift` / `rustc-llvm`）、`backend=`、`purpose=gen1-compile-entry`；
- 源码与标准库闭包：第一行源码指纹 + 缓存键覆盖有序 `semantic_modules()`/驱动、标准库、锁、目标与参数；
- 工具版本与参数：`linker_identity=`、`rustc_identity_digest=`、`rustc_args_json=`、第四行工具身份；`debug` 的 `rustc_identity_digest=none`，由制备器摘要、LLD 身份和内嵌 Cranelift 绑定；
- 目标与 ABI：`target=aarch64-unknown-linux-gnu`、`execution_target=`、`abi=`（`debug`=`aapcs64/priv-i32-bool-v1`，`release`=`aapcs64-linux-gnu`）；
- 独立记录轴：`frontend=semantic-driver/1`、`implementation=independent-m5-ace-impl`（RACE/AACE 选择由 M5 产品入口决定，制备器不改写）；
- 编译器摘要（第二行）与 `key=`。

`preparation.receipt.json` 记录同样字段、`cache_scope=gen1-compile-entry`、按模式区分的 `skipped_stages`、`generation_details`（`direct_ac` 或 `a2r`，含真实阶段、工具参数与 `rustc_invoked`/`a2r_invoked`）、`comparison_only`（对照侧为真）和原有的阶段计时/工具/收据字段。`tools.manifest` 前 6 行兼容不变，之后追加 `protocol`、`mode`、`compile_path`、`codegen_backend` 与 `compiler_key`。

缓存条目按完整键隔离：`debug` 与 `release` 永不互命中（模式、路径、后端、ABI、参数、目标均在键内）；隐式与显式 `debug` 其余输入相同即同键复用。改制备器、后端/链接器身份、优化参数、运行库或源码闭包均换键。仅替换 Bridge 或 Worker 不改变编译器键：每轮都重新校验其摘要/协议并重写本轮 `tools.manifest`（沿用已验编译器）。消费侧还核 `release` 有效参数必须含固定 `opt-level=3` 与断言/溢出检查，`debug` 不得记录 rustc 代码生成参数。旧格式（`format=gen1-compile-manifest/2` 或两行清单）及 `baseline-a2r` 清单不能冒充任一公开模式。命中轮顶层收据不含 `generation_details`（本轮未生成），其产出轮的完整明细在 `produced_by.generation_details` 中。

## 5. 消费准入与失败恢复

消费前在各自边界校验实际工具、来源、收据与预期模式，不在运行时隐含重建：

- `prepared_compile()` / `prepared_worker()` / `prepared_bridge()` / `admit_compile_from()`（及显式 `admit_compile_from_with_mode`）：读取 v3 清单，拒绝旧/非公开模式，核对模式对应的 `compile_path`/`codegen_backend`/`backend`/`purpose`/`target`/`abi`/前端与实现轴、当前源码指纹；读回可执行件验证 ARM64 ELF 与摘要；交叉核对 `preparation.receipt.json` 的全部绑定字段与 `effective_rustc_args`；再经 `validate_tools_dir` 校验 `tools.manifest` 的模式/键/协议/桥与 Worker 摘要。进程内只复用路径，每次都重验当前制备件。
- `gen1-worker` 在启动编译前调用同一准入；请求可用可选 `"mode":"debug|release"` 或环境 `ACE_GEN1_MODE` 指定预期模式，失配以 `gen1.preparation` 拒绝且不启动编译器/不留下工作区。
- `m4_checked_events::compile_entry` 独立复核 v3 模式清单、公开模式、路径/后端/purpose/目标/ABI 一致与可执行件摘要，新增原生件同时核对实际请求、原生产收据、工具清单的编译器键和模式。历史路径也拒绝与现存工具键冲突的清单。它不依赖 Gen1 套件，不在本模块重算源码指纹（完整链路由 Gen1 准入与事件测试入口另行核验）。
- `gen-next` 经 `admit_compile_from`（已完整校验清单/收据/工具）后继续校验 tools 桥；`aac-cert` 的 `evaluate` 与 `emit-cs --gen gen1` 两条 Gen1 读取路径都走 `admit_compile_from_with_mode(..., Release)` 全链准入，并要求 v3 与 `release` 模式，显式拒绝 `debug`（`preparation.mode`：不授予自举认证资格）、`baseline-a2r` 与旧两行清单；Gen2/Gen3 清单读取保持原行为。

预期模式由消费者通过 `ACE_GEN1_MODE`（或 Worker 请求 `mode`）指定；未指定时只接受清单声明的两种公开模式之一，仍逐字段验证。`prepared_*` 与事件入口均不缓存准入结果或失败。独立实验格式见 [§9](#spark-identity)。

失败与恢复行为：

- 缺失/不可用工具、未知/冲突参数在构建或发布前直接报错；缓存条目失配/损坏记录 `cache_refusals` 并隔离到 `<cache>/quarantine/`，再冷建替换；失败/取消不发布半套输出目录，不破坏上一良品条目或已发布的上一目录。
- 失败后显式选择上一良品：直接把 `AAC1053_GEN1_DIR` 指回旧目录（或显式 `admit_compile_from_with_mode(old, ...)`）成功；不自动替换、不用回退结果覆盖首次失败记录。
- 强制冷建 `--cold` 跳过命中重建；对照件 `baseline-a2r` 被所有正常消费者拒绝，不能作为失败回退。

定向单元/集成测试覆盖：模式解析与 CLI 拒绝、缺工具报错、同一模式/跨模式键隔离、显式/隐式 debug 复用、单字段清单/收据/工具篡改拒绝、同路径重新准入、Worker 跨进程拒绝与恢复、取消/重试/显式回退、缓存条目损坏重建。`tests/aac-gen1/src/mode_diff.rs` 预列可忽略非语义字段（路径、准备键、时间、提交、ELF 哈希等），对位置偏移、错误 ABC、错误结果、报告差异逐项报 `DiffFinding`，并有变异控制单测。

## 6. 验证与计时（Spark Linux ARM64，PLAN-1449 T-04）

完整命令、原始日志与收据在 `plan-artifacts/plan-1449/`（merge 折叠进归档计划 §9）。以下为中心实测，制备均为 `target/release/prepare-gen1`（同一最终提交与工具；样本数、中位、范围如实列出）。

### 6.1 构建模式与同源结果

- 默认（省略模式）与显式 `debug` 同键：key `d13ae104…`；显式重新打开为 `cache_hit=true`、跳过全部生成阶段（`total_ms=161`）。
- `release` 同缓存根为独立键 `182c1f89…`，`cache_hit=true` 时 `total_ms=173`；两模式互不命中。改变 LLD 身份（包装脚本不同字节/版本）得到新键 `ac9af57c…` 冷建，恢复原 LLD 回原键命中；改变运行库字节得到新键 `b90b6d2e…` 冷建，恢复原库回原键命中；opt-level 1/2/3 键分别 `a2081de3…`/`1a6e0a65…`/`471b7634…`，原 1406 对照键 `aa0ccdaf…`。
- `debug` 生成路径：`strace -f -e trace=execve`（`PATH=/usr/bin:/bin`、`RUSTC=/bin/false`、`CARGO=/bin/false`）只出现 `prepare-gen1`、`git`、`ld.lld`/`rust-lld`，无 rustc/cargo/A2R；收据 `rustc_invoked=false`、`a2r_invoked=false`。`release` 的 `strace` 与收据显示进程内 `a2r-emit` 后 `rustc --edition 2021 -C opt-level=3 -C debug-assertions=yes -C overflow-checks=yes … main.rs -o …`，`rustc_invoked=true`、`a2r_invoked=true`。
- 负控：未知模式 `fast`/`dev`/`baseline`、重复/冲突 `--mode`、`--mode` 缺值、缺 `ACE_LINUX_ELF_LINKER`（`PREPARATION_REQUIRED`）、无效链接器（`read ELF linker identity`）、缺 bridge、`release` 下 `RUSTC=/bin/false`、`debug` 下缩窄能力（`[authorize] mn.unsupported.host.unauthorized`）均非零退出、报告原失败且不创建输出目录/不换路。
- 同源差分：`spark_gen1` 在 debug/release 与兄弟模式下比较 `14`、`257`、`43`（`81 - 38`）、`missing_name`：报告、位置（`23..35`）、ABC 字节（280/140/210 B，SHA-256 `862944cb…`/`1f922985…`/`a299d418…`）与 AV 执行结果逐项相同；`43` 防止常量代跑。原 1406 对照编译器对 `14/257/43/17/42` 与两模式报告/ABC 逐字节相同、AV 值相同，`missing_name` 均报 `ERROR bind.unresolved 0 23..35` 且无 ABC。
- V-05（两模式各跑）：`m4::checked_events` 12/12 通过（含 Counter 两次调用 `(7,7)`→`(12,5)` 与错实参拒绝）；`spec_param_hir` 4/4 通过（旧 `-30` 断言已翻转为发布/执行，坏实参与零 witness 诊断保持）；`debug` 事件组 30.89s、release 0.78s。
- 消费/Worker：`spark_gen1` 5/5 在 debug/release 均通过（debug 32.86s，release 24.33s；新增两案单例约 4.6s <10s）；`wrong_artifacts…` 记录首拒（模式单字段混换等）后显式回原良品成功；`baseline`、错模式、错摘要、旧清单、坏工具均被消费者/Worker 拒绝且无半成品。取消（构建中 `kill -9`）无输出目录、遗留隐藏暂存可手工清理、原良品仍可用；重试 `--cold` 成功（17.0s）；写失败由故障注入单测保旧条目。

### 6.2 模式选择：`release` 的 LLVM 优化级

同一最终源码/工具，`release` 冷建（release 制备器，1 次/级）与编译器纯执行（7 样本）：

| opt-level | 冷建墙钟 / rustc+链接 | `14` 单例中位（范围） | 5 例小批中位（范围） |
|---:|---:|---:|---:|
| 1 | 66.82s / 57.26s | 0.0290s（0.0282–0.0306） | 0.1189s（0.1058–0.1407） |
| 2 | 72.65s / 63.07s | 0.0237s（0.0131–0.0245） | 0.1163s（0.0866–0.1173） |
| 3（选用） | 66.82s / 57.41s | 0.0236s（0.0134–0.0245） | 0.1143s（0.0966–0.1166） |

执行计时为 7 样本（逐样本已落盘 `plan-artifacts/plan-1449/v06/opt-bench.json`；独立复审在近同时段另测单例中位 0.0176/0.0253/0.0250s、5 例 0.1223/0.1133/0.1130s，三档 ABC 哈希一致）。10–25ms 量级受调度噪声影响显著，三档执行差异在噪声内，不按单次排序。选用 `opt-level=3`：冷建墙钟与 opt1 相当且不劣于 opt2 样本，执行相对 opt1/opt2 不劣，并保留断言、溢出与预算约束。三档均未接近 ≤20s 冷建目标，主因 rustc 大生成源编译 57–63s。

### 6.3 制备、编辑与复用（最终二进制）

| 场景 | 模式 | 样本数 | 墙钟中位（范围） | 收据阶段中位（ms） | 峰值 RSS |
|---|---|---:|---:|---|---|
| 强制冷建 | debug | 3 | 22.04s（18.50–22.13） | 身份 51、工具 48、锁 13、check 3026、direct 发射 18126、链接 330、发布 52、total 21889 | 1.58 GB |
| 强制冷建 | release | 3 | 68.85s（66.28–69.03） | 身份 58、工具 45、锁 4、Gen0 2975、A2R 6003、rustc+链接 59559、发布 43、total 68724 | 1.82 GB |
| 无改动复用 | debug | 3 | 0.17s（0.16–0.17） | total 164（全生成阶段跳过） | 80 MB |
| 无改动复用 | release | 3 | 0.16s（0.16–0.17） | total 154（全生成阶段跳过） | 76 MB |
| 同模块实改（驱动注释，含 Cargo 重编 + 预制） | debug | 2 | 制备 16.82/21.68s + Cargo 3.72/3.71s = 总 20.54/25.39s（中位 22.97s） | check 2913/2987、direct 发射 13124/17888、链接 270/293 | 1.58 GB |
| 同模块实改（含 Cargo 重编 + 预制） | release | 2 | 制备 67.75/58.90s + Cargo 3.72/3.71s = 总 71.47/62.61s（中位 67.04s） | Gen0 2976/2992、A2R 6024/6036、rustc+链接 58361/49480 | 1.82 GB |
| 1406 原参数对照（仅对照） | baseline | 1 | 40.44s | Gen0 3056、A2R 6195、rustc+链接 30791、total 40280 | 1.72 GB |

说明：一次更早的默认模式冷建为 17.93s；同最终二进制另一次强制冷建 18.50s；因此 debug 冷建在 17.9–22.1s 之间波动，不能稳定声称 ≤20s。恢复被编辑源码并重编后制备器 SHA-256 与编辑前逐字节一致（`9a5a364c…`），原缓存键重新命中。

### 6.4 编译器执行与 Worker 链路

| 样本 | debug（中位/范围） | release（中位/范围） | 1406 对照（中位/范围） |
|---|---:|---:|---:|
| 编译器单例 `14` | 0.7555s（0.742–0.762，n=5） | 0.0242s（0.0241–0.0242） | 0.2303s（0.228–0.242） |
| 编译器 5 例小批（14/257/43/17/42） | 3.7574s（3.650–3.949） | 0.1193s（0.119–0.121） | 1.2361s（1.144–1.538） |
| 编译器较复杂已支持样本（helper+局部） | 1.1924s（1.182–1.194） | 0.0310s（0.0309–0.0310） | 0.2980s（0.279–0.488） |
| Worker+Bridge+链接+执行单例 `14` | 2.5541s（2.552–2.629，n=3） | 1.7627s（1.754–1.766） | 未测（对照非消费者） |
| Worker 5 例小批 | 12.7395s（12.567–12.841） | 8.7057s（8.667–8.770） | 未测 |
| Worker 较复杂样本 | 3.0565s（3.047–3.087） | 1.7686s（1.750–1.773） | 未测 |

编译器调用峰值 RSS：debug 单例 15.3 MB / 复杂 15.5 MB；release 6.6 MB / 6.5 MB；baseline 11.3 MB / 11.4 MB。Worker 单例请求父进程峰值 RSS：debug 116 MB、release 110 MB（子进程另计）。所有样本报告/ABC SHA-256 与独立 AV 值一致（`14/257/43/17/42/29`）。

### 6.5 目标评估与适用点

- **完整预制 ≤20 s**：`debug` 实测范围 17.9–22.1s（部分样本达标，3 样本中位 22.0s，较早样本 17.9s），接近但未稳定达标，差约 0–2s 与机器波动；`release` 中位 68.9s，未达，差约 49s，主因 rustc 57–60s 编译大生成源。后续优化方向：直接 AC 发射（`units_admit`+Cranelift emit）仍占约 14–18s；release 若需 ≤20s 须在 `release` 内替换为直接 LLVM/增量，另行验证。
- **单模块编辑 5～10 s**：`debug` 总 20.5–25.4s（Cargo 3.7s + 全量直接 AC 预制），差约 10–15s，无 rustc 增量可用且 `include_str!` 使驱动/模块编辑触发重编；`release` 总 62.6–71.5s（rustc 49.5–58.4s），差约 53–61s。改善需更细的模块闭包/持久化直接 AC 资产或直接 LLVM 增量，归后续计划。
- **无变复用 ≤1 s**：两模式均 0.16–0.17s 达标（优化制备器）；开发配置制备器命中约 2.0s（未改，见 1447 指南）。
- **Gen1 执行时间与适用点**：`release` 编译器纯编译比 1406 对照快约 9.5 倍（单例）与 10.4 倍（5 例小批），比 `debug` 快约 31 倍/31 倍，适合复杂输入、长语料与需要执行性能的场景；`debug` 单例比对照慢约 3.3 倍、5 例慢约 3.0 倍，但远低于 8s 用例预算，适合日常原生开发与高频迭代（无需 rustc/A2R、生成阶段工具最少）。Worker 链路的桥/链接/执行固定开销约 1.7–1.8s/请求，使单例端到端两模式只差约 0.8s，而 5 例小批可见约 4s 差值；因此单例场景主要受 Worker 固定开销支配，不按用例大小自动切换，默认仍为 `debug`，复杂/性能验证显式选 `release`。
- **构建与执行分列**：上表分别给出 Cargo、制备各阶段、编译器执行与 Worker 执行/总壁钟，不把预制时间混入执行时间。

## 7. 适用范围与边界

- 本指南与实现只覆盖 Spark Linux ARM64 编译入口的模式选择、缓存隔离、消费准入、同源差分与回退；不新增直接 AC → LLVM、rustc Cranelift 或优化级实验；不改变产品 M5 实现选择、M7 自举/三代固定点、M8/M8.5 接管条件。
- `baseline-a2r` 对照仅用于同版回归比较，不是公开模式、不参与缓存互用、不得作为错误回退。
- 事件与 spec 形参（V-05）已在两模式重放并记录；M4 集中冻结/签收仍由路线 §4 负责，本案不以两模式通过代替完整 A4/M4 认证。旧 `probe-native-compile` / `spark-compile` 入口保持原兼容行为；旧 `compile.manifest`/`tools.manifest` 前缀仍可被历史读取器解析，但不再准入为公开模式。

## 8. Spark 同源计量（PLAN-1481）

仅在 Spark ARM64 的干净计划专树运行。先依 §2 复建（工具列表显式包含 `--bin ace-aac-bridge`），用同一 runtime-dev 和绝对 LLD。要求 Python ≥3.11、Linux pidfd、可读的本用户 procfs、GNU size 与 objcopy。显式计量会在专树内修改和还原两个已跟踪的 Auto 文件并重编嵌入者，期间独占该树与 target。不可在主检出、共享 target、已有实验目录或认证根上运行。

```bash
export M35_RUNTIME_DIR="$PWD/target/aarch64-unknown-linux-gnu/runtime-dev"
export ACE_LINUX_TEXT_OBJECT="$M35_RUNTIME_DIR/libac_text_runtime.a"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=12
cargo build --offline --locked --release -p ace-aac-gen1-conformance --example gen1-cycle
(ulimit -s 32768 && target/release/examples/gen1-cycle --suite baseline --root "$P/cycle")
python3 -B tests/aac-gen1/examples/gen1-cycle/summary.py "$P/cycle" > "$P/stats.json"
```

`P` 为已登记的 `~/autostack/plan-artifacts/plan-<NNN>`。外层只调度，制备和准入均起新进程。当前实现绑定的 CPU、工具、输入摘要及预算见各根 `manifest.json`。可用 `--phase controls`、`--phase batches`、`--phase edits` 分段复跑，后两项支持 `--mode debug|release` 和 `--round N`，各段用不同新根。先完成控制，再合并同一提交、同一输入的完整样本。汇总命令接受多个根，`--partial` 仅供排查。故障轮单列首败、原因和重放。中断先核 `git diff`、原文备份 `numeric_literal.at`、`semantic_driver.at` 和清单，不覆盖其他修改。强杀可能跳过还原，先逐字节对照备份和预期变异，再恢复本次编辑并重编，不能继续沿用变异件。

- 同源 A/A 以 A、B 标记重复组，顺序按轮交替。每模式每组 3 次强冷批、同根命中、同件暖批和纯编译批，5 对成功编辑/撤销、5 对准确拒绝/撤销和 5 轮工程。每次编辑从独立原件缓存副本出发并先核命中，首次编辑必失，撤销必命中。已见编辑重放、标记变异、十进制分支见证、详细计数和拒绝对照单列。高层整件缓存与 release 的 rustc 增量目录分开，后者无可观察命中分母。无函数级或持久化工程缓存。
- `rows.jsonl` 每行保留有序命令、PID、状态、制备收据、独立断言结果与墙钟。冷建是强冷批的首段。前五例依次为 14、257、43、17、42，整批另含精确的未绑定名称拒绝和八项事件工程场景。暖批复用同一制备件，纯编译批另用独立 AV 验五例和拒绝，均不得重复计入 Worker。多模块工程到事件和 AV 为止，直接 AC 到 ELF 单独计量。原生工程只保留链接输入数量和 ELF，已被链接器回收的对象体积标为空。细分诊断每个函数的对象、CLIF、编译和机器码量在 `native.json`，`self_ns` 互斥，`parents_ns` 标示跨段归属。`define_function` 中除 `compile` 外还包括参数和重定位等工作。
- 每条子命令对所有线程递归采集同刻进程树 RSS，前 10 ms 间隔 1 ms，之后 10 ms。每行取最大值，记录实际最大间隔、读数竞争和并发数。共享页可能重复，短进程可能整段漏采。另报 wait4 的 CPU、块 I/O 和单进程最大高水位，后者可含 exec 前继承页。外层 Python 调度及采样进程不计入被测命令的 CPU、I/O、RSS，父侧准备与判定计入总墙钟。缓存逻辑大小及分配块量为轮末快照。制备器时间槽按 §4 与原生阶段对照，舍入与未覆盖时间单报。
- 完整汇总给出 n、P50、P90、最小、最大。P90 取升序第 `n−floor(n/10)` 项。两组中位差、P90 差、配对差和各组中位绝对偏差用于辨别噪声，保留所有有效样本。原始数据随计划清理，复测须用当前专树重新制备。阈值和历史结果见[专项路线](../design/strategy/v06-ace-performance-roadmap.md#gates)与本案报告。

本入口不改变公开模式、制备清单、Worker 协议与认证。普通固定组不会自动执行计量。

<a id="spark-identity"></a>

## 9. Spark 配置身份实验（PLAN-1482）

沿用 §2 的运行库、工具和环境。独占 Spark 计量窗口，在干净的计划专树选一个从未存在过的目录。不要把 `ACE_GEN1_EXPERIMENT_EXPECT` 留在普通制备或验证的环境中。

~~~bash
cargo build --offline --locked --release -p ace-aac-gen1-conformance --example gen1-cycle
(ulimit -s 32768 && target/release/examples/gen1-cycle --suite identity --root "$P/identity")
~~~

驱动复用 §8 的计量、Worker、独立 AV 与项目样本。先按同根 A 冷、A 命中、B 冷、A 重开命中、A 强冷验证 `none + backtracking` 与 `speed + backtracking`。检查同一目录的交换与修复、缺权限、缓存损坏、进程取消、并发和读回错误。错误参数可能早于首次有效内存采样退出，单列为拒绝见证。成功时目录有 `complete`，每条记录保留来源及计时。选择配置须另做交错同源对照。

| 读取场合 | 允许的制备件 | 调用方义务 |
|---|---|---|
| 普通 Spark | 公开 v3 debug、release | 沿用 §3。普通新 debug 的 `ac1-` 键和原生摘要随制备件一起重验。历史 v3 不能带被截断的新身份 |
| 实验驱动、Worker 和事件 | 仅独立实验格式的 debug | 从制备进程的返回值保留 `pin`，在目录之外按配置和调用轮绑定。只给对应测试子进程传 `ACE_GEN1_EXPERIMENT_EXPECT`，禁止从待验目录生成预期 |
| 跨代及认证 | `gen-next` 仅正式件，两个认证入口仅 v3 release | 实验件、两行清单和对照件都没有认证资格 |

新直接 AC 件在 `native_config` 中保存有效 ISA 及请求权限。在 `generation_details.direct_ac.stage_trace.isa_readback` 中查实际函数数、符号和摘要。命中时从 `produced_by` 下取同一路径。正式制备 CLI 未增加优化级或寄存器分配器选项。详情见[服务边界](../specs/auto-ac/aac-service-boundary.md)。
