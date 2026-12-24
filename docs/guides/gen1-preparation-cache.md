# Gen1 快速预制、分段计时与增量缓存（PLAN-1447）

**适用**　Spark Linux ARM64 的 `ACE_PREPARE_GEN1_COMPILE_ONLY=1` 编译入口制备。缓存只覆盖 A2R 生成的 `aac1053-compile.exe` 及其本轮工具组合；直接 AC 使用的 `debug` 不依赖 rustc 增量目录，`release` 及两种公开模式的接线归 PLAN-1449（`docs/plans/1449-m4-aace-gen1-build-modes.md`，Spark `master` 簿记）。原参数对照与 1449 的优化版 `release` 不能互相命中最终件。

## 1. 命令与前置

按 [1406 复建](../plans/archive/1406-m35-spark-aac-native.md) 在专树准备三库和工具。下列命令都在专树根执行；`P` 是本案登记的材料目录。

```bash
P=~/autostack/plan-artifacts/plan-1447
mkdir -p "$P/tmp" "$P/tools"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=12
export ACE_LINUX_ELF_LINKER="$(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
export ACE_AAC_COLLECTIONS_LIB="$PWD/target/aarch64-unknown-linux-gnu/runtime-dev/libace_collections_runtime.a"
export ACE_PREPARE_GEN1_COMPILE_ONLY=1
cargo build --offline --locked --profile runtime-dev --target aarch64-unknown-linux-gnu \
  -p ace-collections-runtime -p ace-text-runtime -p ace-sched-runtime
cargo build --offline --locked -p ace-aac-bridge -p ace-aac-gen1-conformance --bin gen1-worker --bin prepare-gen1
for f in ace-aac-bridge gen1-worker; do objcopy --strip-debug "target/debug/$f" "$P/tools/$f"; done
export ACE_AAC1053_BRIDGE="$P/tools/ace-aac-bridge" ACE_AAC1053_WORKER="$P/tools/gen1-worker"
```

**原命令（不启用缓存）** 行为保持不变：目录必须是新的绝对路径；只读本轮的 `ACE_PREPARE_GEN1_RUSTC_INCR`（必须是绝对目录，否则按原行为忽略并记录在收据中）；`--cold` 在无缓存时关闭增量目录。

```bash
(ulimit -s 32768 && target/debug/prepare-gen1 "$P/round-legacy")
```

**显式缓存根和强制冷建** 每轮仍必须给一个全新的输出目录。`--cache-dir` 必须是绝对目录，且输出目录不得位于缓存根内。

```bash
# 首次/未命中：构建并发布缓存，再原子发布本轮目录
(ulimit -s 32768 && target/debug/prepare-gen1 --cache-dir "$P/cache" "$P/round-1")
# 输入未变：校验并复用已发布的编译器，只重新校核/组装工具
(ulimit -s 32768 && target/debug/prepare-gen1 --cache-dir "$P/cache" "$P/round-2")
# 强制冷建：忽略命中，关闭共享增量目录，重新执行 Gen0 检查、A2R、rustc/链接
(ulimit -s 32768 && target/debug/prepare-gen1 --cache-dir "$P/cache" --cold "$P/round-cold")
```

**增量目录冲突** 同时给出 `--cache-dir` 与 `ACE_PREPARE_GEN1_RUSTC_INCR` 时，环境变量必须解析为 `<cache-dir>/incr`（同一目录），否则直接拒绝并给出冲突说明。接受时实际目录是 `<cache-dir>/incr/<隔离键>`；收据记录策略、环境变量解析结果和生效目录。`--cold` 仍先做冲突校验，随后关闭增量。

**优化制备器** 开发配置（`cargo build`）保留原调试断言与开销，命中轮此前实测 1.87s（122 MB 可执行件逐轮内容摘要与复制占主要时间）。实测同源 `cargo build --release -p ace-aac-gen1-conformance --bin prepare-gen1` 不改变仓库默认 profile；最终样本命中轮 0.19～0.23s、冷建 48.54～48.83s（早期 `rel-r1` 一次样本为 0.224s/54.5s，含当时他案占用），开发配置冷建 87.36s。日常制备建议使用优化制备器：

```bash
cargo build --offline --locked --release -p ace-aac-gen1-conformance --bin prepare-gen1
(ulimit -s 32768 && target/release/prepare-gen1 --cache-dir "$P/cache" "$P/round-1")
```

`include_str!` 使语义模块/驱动改动触发 Cargo 重编（开发配置实测见 §6）；本案保留嵌入源码，不采用运行时读取，避免跨树读取与模块闭包漂移。

## 2. 三个生命周期

1. **Gen0 预制工具**　`prepare-gen1` 及其嵌入的语义模块、驱动、标准库、锁和 A2R/Rust 生成器身份进入最终键；`prepare-gen1` 可执行件内容摘要（`preparer_digest`）和 `compile_fingerprint()` 一并绑定。工具链与 Rust 版本重编后不会误用旧件。
2. **rustc 增量目录**　只在显式缓存根 + 兼容构建间沿用，隔离键由 `rustc 身份（版本输出与可执行摘要）`、目标/ABI、有效代码生成参数（去掉输出位置与增量路径）和专树（`CARGO_MANIFEST_DIR` 的规范路径）计算。源码编辑改变最终键但保持隔离键，仍使用同一兼容目录；`--cold` 关闭增量。目录存在本身从不视为命中。
3. **最终编译器**　按完整输入键精确匹配：有序模块名和内容、驱动、标准库、装配参数（owner、预算、配额、目标、provider）、`Cargo.lock`、Gen0/生成器身份、后端/用途及版本、宿主目标、rustc 与链接器身份和有效参数、运行库摘要、格式版本。每轮输出目录、缓存根、生成/存储目录和增量目录路径不进入键。

**工具**　每次制备都重新读取 `ACE_AAC1053_BRIDGE`/`ACE_AAC1053_WORKER`（或制备器同目录的 `ace-aac-bridge.exe`/`gen1-worker.exe`），校验 ARM64 Linux ELF 头、程序段与节表完整性（错架构、截断、越界拒绝），扫描协议标记（Bridge `AQ01`/`AR01`，Worker `gen1worker/1`），再分别绑定内容摘要、字节数和协议。只替换 Worker 或 Bridge 时编译器键不变，命中复用编译器，但本轮重新校验工具并重写 `tools.manifest`。工具不合协议或内容不合法会在任何构建、缓存写入或发布之前拒绝。

## 3. 发布、并发与失败

- 每轮先写同父目录的隐藏暂存目录，全部文件、清单、工具和收据就绪后一次 `rename` 为新输出目录；失败或取消清理暂存，不留下半套工具。
- 缓存条目布局为 `<cache>/entries/<key>/{compiler.exe,compile.manifest,receipt.json}`。发布前读回校验编译器摘要与 ELF；旧条目先移到备份，整轮成功后删除；轮发布失败时恢复旧条目。
- 每个键用 `<cache>/locks/<key>.lock` 串行协调（创建独占锁、记录 pid/时间；进程不存在或超时即视为陈旧锁）。兼容增量工作区另有 `<cache>/locks/incr-<iso>.lock` 串行化共享生成的稳定路径 `<cache>/work/<iso>/generated-compile`。
- `--cold` 有意跳过查键并直接冷建；既有坏条目在该路径不产生拒用记录，而由完整验证的新件覆盖。正常查键路径的拒用、隔离和同路径重建证据见上（收据 `cache_refusals`/`quarantined_entries`）。
- 命中路径先完整校验条目的 `compile.manifest`（键、指纹、用途、后端、格式、运行库、工具/链接器/rustc 身份、规范化有效参数）、编译器摘要与 ELF、收据键。任何一项失配即记录 `cache_refusals`，把坏条目移入 `<cache>/quarantine/` 并重新冷建；收据有据可查。强制冷建可在同一键路径重建。
- 清单保持历史读取前缀：`compile.manifest` 前 4 行为指纹、摘要、运行库、rustc `-vV`，第 5 行 `rustc_args=`，之后追加 `key/purpose/backend/format/linker_identity/rustc_identity_digest/rustc_args_json`；`tools.manifest` 前 6 行仍为原有桥/worker 摘要和来源，之后追加 `protocol` 与 `compiler_key`。旧读取器忽略追加字段，旧目录清单仍可读取。

## 4. 计时与收据

每轮输出目录写入 `preparation.receipt.json`（`schema: aac-gen1-preparation/1`）。字段分开记录：

- `backend`（`a2r`）、`purpose`（`a2r-compile-entry`）、`cache_scope`（`a2r-compile-entry-only`）、`cache_hit`、`forced_cold`、`key`；
- `timings`（毫秒）：`identity_ms`（工具/运行库/制备器身份与键）、`tool_validation_ms`、`lock_wait_ms`、`cache_lookup_ms`、`gen0_check_ms`、`a2r_emit_ms`、`rustc_link_ms`、`publish_ms`（校验+发布）、`total_ms`；
- `skipped_stages`：命中轮为 `["gen0-check","a2r-emit","rustc-link"]`，冷建为空；
- `rustc_args`（实际含增量参数）、`effective_rustc_args`（规范化）、`incremental_policy`、`incremental_dir`、`effective_incremental_dir`、`configured_incremental_dir`；
- `children`（身份探针、Gen0 检查、A2R 发射、rustc 调用参数与耗时）、`identity_children`、`tools`（来源、摘要、协议、字节数）、`produced_by`（命中时引用产出条目收据）、`notes`（工具路径、专树、环境变量解析、冲突处理）；
- `cache_refusals`、`quarantined_entries`（有据可查的拒用与隔离）。

Cargo 工具构建和用例时间在外部记时，不混入 `preparation.receipt.json` 的阶段时间。用例仍通过 `AAC1053_GEN1_DIR` 消费本轮目录，进程启动/摘要校验在用例前完成。

## 5. 交给 1449 的可复用接口

`preparation_cache` 模块（`tests/aac-gen1/src/preparation_cache.rs`）导出：

- `KeyInputs::key()`：按 `purpose/backend` 分开的全字段键；`normalize_rustc_args` 去除输出位置与增量路径；`incremental_key(tool, target, codegen_args, tree)`。
- `inspect_tool(kind, path)`：ELF 完整性 + 协议标记 + 摘要绑定；`render/parse_compile_manifest`、`render/parse_tools_manifest`、`validate_tools_dir`。
- `PrepareRequest`/`prepare_with_cache`：调用方提供键输入、目标/用途、有效代码生成参数、`IncrementalPolicy::{Disabled, LegacyDirect, CacheIsolated}`、工具来源与构建闭包；闭包按阶段计时并返回编译器路径。命中时不调用闭包。
- `StageTimings` 与收据 JSON 格式。

1449 接入 `debug`/`release` 时只在 `purpose/backend`、实际生成路径、有效参数和工具/运行库身份上区分键；直接 AC 的 `debug` 用 `IncrementalPolicy::Disabled`；原 A2R 参数对照保持单独的开关键/材料目录，不能被优化版 `release` 命中。身份、锁、发布、收据和冷建入口直接复用，不复制第二套实现。

## 6. 实测与边界（Spark Linux ARM64）

完整命令、原始日志、收据和样本在 `plan-artifacts/plan-1447/` 与 PLAN-1447 §9。主机为 Spark Linux ARM64（`rustc 1.100.1 20ddd0171`、LLVM 23.1.5、LLD 路径见 §1），空载采样；原始路径与本轮比较使用相同输入、工具和预算。

**准备与命中（release 制备器，同一输入）**

- 冷建缓存未命中：三次墙钟 48.83s、48.54s、48.56s，中位 48.56s、范围 48.54～48.83s；收据 `total_ms` 48.36～48.72s，其中 Gen0 检查 3.17～3.28s、A2R 发射 6.46～6.52s、rustc+链接 38.42～38.76s、身份 0.07s、工具校验 0.05s、校验发布 0.05～0.06s。
- 无改动跨进程重开：五次 0.20s、0.20s、0.23s、0.19s、0.20s，中位 0.20s、范围 0.19～0.23s；收据 `total_ms` 179～217ms（`identity_ms` 57～77ms、`tool_validation_ms` 51～60ms、`cache_lookup_ms` 22～29ms、`publish_ms` 30～49ms），`skipped_stages=["gen0-check","a2r-emit","rustc-link"]` 且三段均 0，真实 Worker 返回 14 与宽值 257。命中轮 strace 只见 `rustc -vV`、`cc --version` 身份探针，没有 `main.rs` 编译；冷建 strace 见 `rustc --edition 2021 -C debug-assertions=yes -C overflow-checks=yes main.rs -o …` 及 `cc → collect2 → ld`。
- 强制 `--cold`：忽略命中并关闭共享增量目录，收据 `skipped_stages=[]`，Gen0/A2R/rustc 均重新执行；真实 Worker 仍得 14。
- 开发配置（`cargo build`）：冷建 87.36s（身份 1.07s、工具校验 0.61s、Gen0 18.06s、A2R 29.96s、rustc+链接 37.12s、发布 0.15s）；命中轮 1.87s（此前同源开发二进制实测，收据 total 1.854s）。<1s 目标只有优化制备器达标，开发制备器的 1.87s 差距来自未优化 blake3 对 122 MB 制备器可执行件与 52 MB 工具的内容校验/复制；保留开发路径并如实报告差距。

**编辑与失效（release 制备器，`--cache-dir` 同一缓存根）**

- 临时在 `tests/aac-syntax/semantic_driver.at` 追加报告标记再恢复：驱动/指纹/制备器身份改变后未命中，重建后直接运行编译器报告实际含 `aac.marker/1 gen1-prep-edit-marker`；恢复后重新构建的制备器 SHA-256 与原始逐字节相同，命中原键，报告无标记。输入模块 `aac/semantics/choices.at` 评论改动同样改变键并冷建（新键），恢复后回原键命中。运行库副本追加字节、制备器副本追加字节分别得到不同键并冷建，旧最终件均未被消费。同源 A2R 原参数与带 `-C opt-level=1` 的条目键不同，且被篡改到同键的优化参数条目在消费前以 `compile.manifest effective rustc arguments mismatch` 拒用、隔离并重建（`cache_refusals`/`quarantined_entries` 有记录）。
- 单模块真编辑（`choices.at` 注释；含 `include_str!` 触发的 Cargo 重编）：两次预制墙钟 39.94s、37.56s（中位 38.75s、范围 37.56～39.94s；收据 `rustc_link_ms` 29.5s、27.9s，比首轮冷编译 38s 少约 9～10s，真实复用了同一隔离增量目录）；驱动标记编辑冷建 40.61s。Cargo 重编计入：开发配置两 bin 4.80s（仅 `prepare-gen1` 的多次重编 4.50～5.01s），release 两 bin 4.84s（仅 `prepare-gen1` 3.57～5.30s）。原路径同编辑的 release 无缓存对照 46.16s（收据 rustc 36.14s），debug 无缓存对照 87.36s；无缓存每轮完整重编，不保留增量。
- 稳定增量目录与独立冷建输出比较：同一输入，稳定增量首建与后续预热未命中（不同键）的 `compile.manifest` 摘要（blake3）同为 `633af211…`；关闭增量的独立冷建产出 `473066b7…`（ELF 第 25 字节起布局不同；对应 SHA-256 分别为 `84994980…`/`13c2b856…`，见同机 `sha256sum` 记录），但报告头、ABC（`110ecfaf…`）和真实执行 14/257 一致。记录为增量布局差异，语义与消费者判据一致；增量目录自身不因存在被视为命中。
- 工具替换与拒绝：仅替换同协议、不同内容的 Worker 或 Bridge 时，两者均命中并复用同一编译器字节（0.17～0.19s），新 `tools.manifest` 绑定新摘要与协议且 `compiler_key` 不变；真实启动替换后的 Worker/Bridge 返回 14，且证据中的 `compiler_blake3`/`bridge_blake3` 对应本轮文件。错架构 Bridge、截断 Worker、去掉协议标记的 Worker 在 0.08～0.13s 内拒绝且不产生输出目录；伪造编译器摘要由 Worker 在消费前报 `gen1.preparation` 拒绝，恢复后得 14。
- 并发与中断：两进程同时争用同一未命中键，只构建一次（一进程未命中 48.54s，另一进程等待 47.96s 后命中），两轮均得 14；杀掉构建中进程后无输出目录、旧锁按进程消失清理，另一进程重新构建 48.56s 并得 14；重开旧目录仍得 14，新目录重试得 257，错误源被拒后仍得 14。写失败注入（条目写入/轮发布前）由单测证明保留旧良品且不产生半套轮目录。

**总耗时与目标（目标由 1449 综合评估）**

| 场景 | Cargo | 预制墙钟 | 到首例结果 | 目标 | 达标/差距 |
|---|---:|---:|---:|---:|---|
| 冷建（release） | 已构建（首次 release 全依赖 81s；本例后续 4.4～4.8s 重编不含） | 48.54～48.83s（中位 48.56s） | 48.83+1.32=50.15s | ≤20s | 未达；差约 28.5s，rustc/链接冷编译 38.4s 为主 |
| 单模块编辑（release，含 Cargo 重编） | 4.80～4.84s（两 bin） | 37.56～40.61s（中位 39.94s） | 37.56+0.52=38.08s（首例，release Worker） | 5～10s | 未达；差约 28s（rustc 27.9s + Gen0/A2R 9.8s + Cargo 4.8s）；增量相对无缓存节省约 8.6s |
| 无改动重开（release） | 无 | 0.19～0.23s（中位 0.20s） | 0.20+1.26=1.46s | ≤1s | 预制达标；首例另计 Worker 执行约 0.5～1.3s |
| 原路径无缓存（debug 对照） | 4.5～5s 重编 | 87.36s | 87.36+1.32=88.68s | — | 原命令基线 |
| 原路径无缓存（release 同编辑对照） | 4.38s | 46.16s | 46.16+0.52=46.68s | — | 同机同源对照 |

**Gen0 优化实测结论**　采用独立 `cargo build --release -p ace-aac-gen1-conformance --bin prepare-gen1` 的优化制备器作为制备建议入口，不改仓库默认 profile。相对开发制备器：冷建 87.36s→48.54～48.83s（其中 Gen0 18.06s→3.2s、A2R 29.96s→6.5s、身份 1.07s→0.07s、工具校验 0.61s→0.05s，rustc 持平），命中 1.87s→0.19～0.23s。源码编辑的 `include_str!` Cargo 重编（开发约 4.5～4.8s）已计入开发总耗时；运行时读取方案未采纳，避免跨树读取与模块闭包漂移。A2R 路径的完整预制 ≤20s 与编辑 5～10s 仍未达标，根因在 rustc 大生成源的冷/暖编译与 Gen0/A2R 开销，由 1449 结合直接 AC `debug` 与优化 `release` 综合评估；1447 不增加公开模式，原参数对照与优化版隔离。
