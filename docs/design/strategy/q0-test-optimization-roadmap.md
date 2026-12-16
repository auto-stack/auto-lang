# Q0 与 Q1 · 测试优化路线

2026-12-16 · r3 · Q0 是 [v0.6](../../roadmap-v0.6.md#v06-q0) 在 M3 前的独立专项，目标与约束见 [Design 81](../81-q0-test-cost-and-daily.md)。

<a id="q1-closeout"></a>

## Q1 收尾与后续复核

2026-12-16，Q1 专项到此收尾。M3 继续推进，普通 ACE 热测的 **300 秒目标仍未达成**。预算脚本保留 240 秒提醒和超出 300 秒返回非零的行为。日常开发继续用 `cargo t` 或 `cargo t daily`，热启动整命令目标各 60 秒。交付按改动选择完整职责组，里程碑批量窗口仍须错开。

Windows x64、6 槽、OMP/MKL/OpenBLAS 各 1 线程。冻结版本 `641b5fecce` 的普通四组热测为 **756.815 秒**，6721 通过、32 项按原条件排除，超预算 **456.815 秒**。开发期曾在 1267.287 秒复测中出现 1 项 IPC 截止失败。合入功能门与最终热测均通过，仍按 [D-1141-01](../../plans/KNOWN-DEBT-AND-RISKS.md) 单独跟踪。准备、并发干扰、首败与历史波动见[实测记录](../../guides/q0-test-cost.md#q1-stage-results)。合入验证包含更多职责组，单独记录在[交付报告](../../reports/q1-tests.md)。

### 何时重新投入

- 固定组维护者保留端到端计时和归档、发现、进程、文件及内部阶段报告。相同配置下，热测整命令增幅超过 20% 且增加超过 3 秒，或新增单项超过 5 秒时，先查可比性、并发和变更来源。日常入口超过 60 秒立即按日常预算处理。
- ACE 标准库与后端维护者承担 300 秒差额。若定位到可稳定复现的新增耗时，随对应模块修复。若纯 Auto 工具链能跨用例复用编译状态或减少进程边界，再评估整套调度、产物校验和隔离成本。此前暂停以压低整套时间为唯一目的的改造。
- 复核用同一版本和同一环境，单独计准备，核对四组的原生 ID、平台排除、子项和真实产物。只在普通四组完整通过且热启动整命令不超过 300 秒时关闭差额。跨语言编译、恢复、故障注入和硬截止判据保留。

## Q0 执行方式

Q0 直接按下表分项实施，不占用计划编号。原分支 `codex/q0-tests` 的开发和实测记录已随 `97e543392e` 合入主线。Q0-01 至 Q0-07 仅标识专项内的工作范围，验收状态以实测记录为准。

定向测试可与 [1351](../../plans/archive/1351-m2-windows-regression-stability.md) 和数组系列的收尾并行，完整回归在合并前避开其他批量窗口。M2 标签与债务处理、数组和内存验收仍由原路线负责。

## 交付顺序

| 编号 | 交付 | 前置与移交 | 状态 |
|---|---|---|---|
| Q0-01 | 固定组与模块成本基线 | 核对选例、准备、执行与异常成本，供 02～06 复核 | 已记录 Windows 基线 |
| Q0-02 | 成本报告与预算比较 | 沿用现有报告器，区分整命令耗时和各阶段成本 | 已接入计时与比较 |
| Q0-03 | 构建与准备复用 | 核验工具和产物身份，消除重复准备 | 已接入同树复用 |
| Q0-04 | ACE 执行优化 | 依据 01～03 的净执行成本确定优先级，先查 ace-av、ace-a2x、Torch/BLAS 与重复启动 | 8 项剩余失败已闭合；4/8 线程单轮已跑完 6,258 项；距 300s 目标仍有差额 |
| Q0-05 | 其他职责组优化 | 先查 a2r-std、auto-media-core、auto-tool-execution 与基础设施组，按实测选择 | 已优化图片内核与夹具定位 |
| Q0-06 | 重建 daily 和 smoke | 01 产出选例表，02 提供计量，03 解决热准备，按 04/05 实际依赖接入。核两种日常入口与覆盖负控 | 已接入日常入口 |
| Q0-07 | 持续治理、联合验收 | 汇总同版结果、复审流程、责任人和回归阈值，更新规范及后续路线 | 持续预算已接入；待静默窗单实例 ACE 整单全绿后合入 |

开发可按模块并行。计时窗口单实例，避免用互相抢占资源的结果做预算裁定。

## 三次检查

1. **基线可复核**。逐组说明入口、实际分母、计时边界、主要成本与未决项。单组与聚合各自计量，历史耗时不能代替新候选。01 未能解释的缺测由 02 补观测后定向重测。
2. **优化可复现**。按节省的整命令时间排序。兼顾冷启动、热启动、增量修改，保留功能失败和缺证。没有证实重复构建时停止猜测性改造，按数据重新分配后续任务。
3. **日常回归可长期执行**。同一冻结输入下，默认入口与 daily 代表集相同，关键故障负控有效，各自热启动整命令 ≤60 秒。smoke 目标 ≤10 秒，ACE 原预算按适用组执行。5/10 分钟聚合目标逐项给出实测、差额和处置。保留原完整组、正式压力和跨仓责任，不得把失败或缺测转成通过。未满足一分钟目标不得宣称 Q0 达标。

专项收尾由 07 复核所有适用证据和预算例外。触发周期回归时按[批量规则](../../../scripts/full-regression.md)由主检出单实例执行，复用同版有效结果。将持续测量及超支处置交回各模块，M3-A 接收语言覆盖矩阵，M3-B 在专用 Linux 环境另建平台基线。

## 2026-12-13 · 单树实测记录

本轮在 Windows x64、i5-13600KF、同一专树执行。批量取 nextest 4 线程，OMP、MKL、OpenBLAS 各 1 线程，保留原资源组、截止与过滤。机器还有日常负载。实测秒数取自外层墙钟，特别标注的单项取自 nextest 或 Rust harness。各轮负载不同，不将单项或并发累计时间折算成全量节省。

### 首轮与瓶颈

- 原日常入口 74 项，同树首次 127.36 秒、热启动 12.50 秒。扩展后中间版本 85 项，改动共享代码后首轮 94.422 秒。日常目标针对热启动。扩大测试档优化范围的实验首次耗时 309.35 秒，已撤回，保留单独的图片依赖优化。
- 388df3b80c 上 `cargo t all --timings` 耗时 691.93 秒，35 个调度单元中 32 个通过，执行 1,612 项，条件排除 14 项。构建与列举占 440.45 秒，执行占 249.53 秒。首败共 13 项，涉及外仓夹具、4 个文件的旧哈希和图片排空截止。对比 cae97b7a8f 核实 4 个文件只增加了 Web 模块、ListSameRef、数组语法与 Web 交付说明，更新整文件绑定，保留原认证收据。图片用例保留 3200×2400 输入、Lanczos3 和 60 秒截止。
- ACE 首次准备缺少 auto-ui 夹具，219 秒失败。修正检出路径后，重新准备 1,299.17 秒。`cargo t ace --run-prepared` 1,961.14 秒失败。workspace 原选中 6,213 项、排除 21 项。1,800 秒截止时 3,109 项有终态，11 项失败。使用同归档和校验过的原清单只补未执行项，第一轮 1,815.27 秒又超时，678 项有终态、5 项失败。第二轮 382.35 秒，2,426 项有终态、7 项失败。三轮互斥并集 6,213 项、23 项失败。独立 adapters 129 项通过、batch 12 项中 2 项失败、facade 247 项通过。补测不撤销原超时，也不构成一次完整通过。
- 首轮主要热点包括 `stdlib_autodown_runner_1286` 单项 895.97 秒、`mac_sysplat_1257` 585.18 秒、`stdlib_a2c_a2ts_1256` 第一批 565.23 秒，后两项均反复发布大批工件。另有 `kv_zip_1064` 137.39 秒、`bstr_1064` 131.74 秒。单项已经超过聚合目标的情况须继续拆解内部成本。

### 变更与复核

- CST 按树复用叶节点和换行位置。AV 在原存储限额内分批发布，`stdlib_asm_972_math_i64_av` 优化前 88.60 秒，优化后分别观察到 16.52、55.50 秒。4 份输出各 2,292 个 block，按相对路径和文件 SHA-256 排序汇总的摘要一致，为 `38224482261a7072a513c1f7a7388c620c5d4859fc2e39b905d7fe8e09a00e4c`。
- A2X 分层批量写入，每批至多 256 项，保持按返回 ID 建立来源关系。接近配额时回到逐项检查。重复哈希移出循环。1195 的 ABI、HTTP、TLS 等 9 项隔离复测通过，保留 10 秒门槛。存储、配额、只读与恢复 11 项全过。包含上述 macOS 组装、A2C/A2TS 第一批、JSON、进程和切片的 49 项单线程测试全部通过，执行 272.56 秒，含构建共 325.43 秒。此处测的是 Windows 上的组装检查。
- 旧协议夹具改用现役 AV 验证正确与错误预期，两条路径都要求未选项保留 NOT_RUN。对 legacy inventory 明确验证退役拒绝，另查现役语言套件的多引擎身份。原始算术、取负、分组表达式的字节断言保持。恢复 std.json 跨模块可见性，原四个 JSON 失败项均已复测通过。
- 119 个固定组测试、62 个成本报告与预算测试、11 个工具准备测试通过。原日志和探针不入库。使用指南给出选组、冷热计量、相对比较与超支处置流程。

### 冻结验证

工具链为 cargo 和 rustc 1.98.0、cargo-nextest 0.9.138，Cargo.lock SHA-256 为 `f5eecabe5c8764389f3123f00075d90bfb179ea9ad05818eb841aaf3ba2024c1`。计时取自[外部预算命令](../../guides/q0-test-cost.md)。运行前没有清理共享缓存。

| 代码提交 | 入口与状态 | 通过 / 排除 | 整命令秒数 | 结论 |
|---|---|---:|---:|---|
| a07114c3fe | daily，共享代码改动后 | 87 / 0 | 96.991 | 构建和列举约 87.67 秒，首次反馈仍可能超过一分钟 |
| a07114c3fe | smoke / daily / 默认，热 | 2 / 0、87 / 0、87 / 0 | 3.246 / 8.943 / 9.145 | 通过，外部比较与两份离线报告均可生成 |
| faaaeb779c | daily，媒体测试改动后 | 87 / 0 | 17.900 | 增量观察 |
| faaaeb779c | smoke，热 | 2 / 0 | 4.087 | ≤10 秒，两个 ID 均属于 daily |
| faaaeb779c | daily，热 | 87 / 0 | 8.999 | ≤60 秒 |
| faaaeb779c | 默认，热 | 87 / 0 | 10.160 | ≤60 秒，87 个 ID 完全相同，无增删或单项超阈值增长 |

两轮均保留原库 74 项，另选 13 项。最后一次默认入口中，JSON 的 AV、AC、A2R 实产物联合检查耗时约 1.67 秒。开发者可直接调用默认入口，预算工具只为同口径验收计时。以上数据没有覆盖全新专树从零构建这 87 项的成本。

a07114c3fe 上 `cargo t all` 用时 414.04 秒，唯一失败为 `resize_backlog_gauge_lifecycle_controls`。图片负控从 66.67 秒降到 2.57 秒，另一个测试的六项工作可能在两次采样之间排空。修复只在该测试中持有首次发布所需的缓存锁，观察到真实积压后放行，完成与关闭断言共享原截止。媒体组 62 项通过、2 项条件排除，积压检查另起进程 30 次均通过。

集合运行时镜像以真实根目录准备，消除带有 `../..` 的路径重复计入 Cargo 配置的问题。校验了原库、同长度篡改、恢复和共享库不变。直接调用 Cargo 触发了额外的 release worker 构建，耗时 240.92 秒。同树指定已构建 worker 后为 8.76 秒，包含既有缓存差异。正式选组仍由准备工具绑定相应 worker。

### Windows 固定组基线

faaaeb779c 上 `cargo t all --timings` 返回 0，整命令 225.63 秒，达到 600 秒目标。执行 1,621 项，14 项按原条件排除，35 个调度单元全部通过。可单独观测的构建与列举约 84.35 秒、执行约 132.58 秒。其余包含启动、准备和计量等开销。下表为本次聚合内的墙钟，包之间可共享构建缓存。单独启动某组可能得到不同结果。与首轮相比同时存在热缓存、负载、代码和选组差异。

| 固定组 | 执行 | 条件排除 | 墙钟秒 |
|---|---:|---:|---:|
| `a2r-std` | 116 | 0 | 19.19 |
| `infra-ace-cost-report` | 62 | 0 | 17.78 |
| `infra-meter` | 11 | 0 | 15.05 |
| `auto-lang` | 78 | 0 | 14.93 |
| `infra-fixed` | 119 | 0 | 14.31 |
| `auto-tool-execution` | 53 | 0 | 12.72 |
| `auto-gen` | 33 | 0 | 12.21 |
| `auto-playground` | 16 | 0 | 11.63 |
| `auto-api-gen` | 5 | 0 | 9.19 |
| `auto-test-cases+case-pilot` | 40 | 0 | 9.06 |
| `auto-generation-core` | 58 | 0 | 8.60 |
| `auto-host-runtime` | 143 | 0 | 8.26 |
| `auto-stdlib-assembly` | 40 | 0 | 7.23 |
| `auto-macros` | 13 | 9 | 5.89 |
| `auto-media-core` | 62 | 2 | 5.77 |
| `auto-ace-config` | 1 | 0 | 5.10 |
| `auto-test-case` | 169 | 0 | 5.01 |
| `auto-ape` | 38 | 0 | 4.24 |
| `auto-atom` | 53 | 0 | 3.28 |
| `auto-val` | 150 | 0 | 3.12 |
| `shim-metadata` | 16 | 0 | 3.11 |
| `auto-s2s` | 12 | 0 | 2.85 |
| `auto-api-contract` | 24 | 0 | 2.81 |
| `auto-cache` | 63 | 0 | 2.74 |
| `auto-bindgen` | 47 | 0 | 2.70 |
| `auto-gen-core` | 12 | 0 | 2.47 |
| `auto-text-core` | 69 | 3 | 2.44 |
| `auto-project-model` | 42 | 0 | 2.42 |
| `auto-terminal-core` | 7 | 0 | 2.30 |
| `auto-tool-protocol` | 20 | 0 | 2.21 |
| `auto-diagnostics` | 1 | 0 | 2.09 |
| `web-delivery-controls` | 19 | 0 | 1.88 |
| `generated-delivery-controls` | 15 | 0 | 0.81 |
| `infra-ace-policy` | 12 | 0 | 0.51 |
| `infra-pilot-cli` | 2 | 0 | 0.47 |

### ACE 常规复测与未闭合项（2026-12-14）

在 faaaeb779c 上重建 `cargo t ace --prepare-only` 的 4 份归档，耗时 564.37 秒。主要工具构建为 ABI 133.4 秒、store-gc 106.1 秒、A2X 50.5 秒、AV providers 34.2 秒。与首次准备的缓存不同。核对选例，原 workspace 6,213 项全部保留，另有 1347 的 23 个 core 和 8 个 AV 测试。固定组、成本记录和准备清单的源码指纹一致。

| 轮次 | 选中 | 有终态 | 失败 | 未执行 | 墙钟秒 |
|---|---:|---:|---:|---:|---:|
| workspace 首轮 | 6,244 | 3,386 | 1 | 2,858 | 1,826.28 |
| 同归档补缺 | 2,858 | 2,858 | 11 | 0 | 660.38 |
| adapters | 129 | 129 | 0 | 0 | 12.78 |
| batch | 12 | 12 | 0 | 0 | 27.27 |
| facade | 247 | 247 | 0 | 0 | 53.86 |

`cargo t ace --run-prepared` 整命令耗时 1,922.60 秒、退出 1。workspace 触及原 1,800 秒截止。补缺通过同树的固定驱动、执行租约及原归档，按首次缺失的原生 ID 重新发现，校验两个终态集合无交集且并集等于原分母。workspace、adapters、batch、facade 原条件排除分别为 21、6、0、5 项。首次和补缺分开保存。运行时间仍超过 300 秒目标，不能签署 ACE 整体通过。

| 同一原生测试 | 较早执行秒 | 本次执行秒 |
|---|---:|---:|
| stdlib_autodown_runner_1286，通用语料 | 895.97 | 303.19 |
| mac_sysplat_1257，组装和生成 | 585.18 | 68.47 |
| stdlib_a2c_a2ts_1256，第 1 批 | 565.23 | 133.01 |
| 第 2 批 | 558.50 | 149.28 |
| 第 3 批 | 489.61 | 142.55 |
| 第 4 批 | 483.69 | 133.68 |

首轮及补缺合计 12 个失败项中，有 4 个在修复后定向复测通过。64 KiB 字符串 A2R 用例曾超 16 MiB 配额 132 字节。批量写入接近限额时尝试回收 SQLite WAL，重新测量全部实际空间，配额和原始用例均未修改。第一次复测遇到 sccache 服务通信中断，重新编译后原例执行 19.04 秒通过，配额等 11 项也通过。另 3 个 native collections 用例涉及并发重建同一运行库，统一解析根目录后，整组 6 项按 nextest 原配置并发复测两轮均通过。单独修正镜像路径的首次尝试未解决多进程问题。

以下 8 个用例两次均失败。保留原始失败和断言。

- ACE TestCase 和 M1 维护者需核对 PLAN-1317 退役后的原始语料与接替关系。涉及 `governance::reuse_obligations_run_green_via_original_suites`、`governance::v07_emit_not_run`、language_conformance 中的 `ace_m1_base_suite_green`、`ace_m1_base_negative_oracle_fails`、`ace_m1_golden_drift_is_red`、`ace_m1_tr_native_suite_green` 和 `semantics_protocol::probe_adapter_v1_pilot_untouched`。旧 VM 与转译器已返回退役错误。原 M1 BASE 报告有 42 个通过、29 个 VM 错误、26 个 A2R 错误。接替验证仍须覆盖正确执行、错误预期、金样漂移及只生成不执行。
- AV 语料维护者需核对 `source::av_source_inventory_denominators_replayable` 中的 AP-11 标记及旧 VM 目录迁移后的分母。首次断言停在 AP-11，不据此声称后续库存已核验。
- ACE 标准库与后端维护者需继续测量通用语料内的逐后端构建、落盘和执行成本。以保留原语料、真实产物、原截止且单次完整回归通过为关闭条件。热启动目标依然为 300 秒。

### 最近一次复核

提交 4ebfdb9b6c 包含配额与并发修复。此版本 `cargo t daily` 增量首次 27.604 秒，热启动 11.881 秒，`cargo t` 热启动 11.369 秒，`cargo t smoke` 热启动 3.627 秒。两个日常入口仍是相同的 87 项，smoke 两项。复核 `cargo t all --timings` 返回 0，耗时 224.72 秒，35 个调度单元、1,621 项通过、14 项条件排除。与上表的可计时用例 ID 集合相同。

此版本的 ACE 证据为定向复验。另以 nextest 联合验证存储、配额、恢复、64 KiB 字符串和原生库篡改检查，13 项全部通过，执行 21.53 秒。最近一次 ACE 全量尝试对应 faaaeb779c。运行期间 master 的 2a98ed8b7a 未并入本次测试。Windows 批量不执行 Linux 或 WSL，正式 ace-perf 和外仓 UI、Man 发行验证仍归原入口。已有编译告警留在原日志，未将其计为零告警。日常和 Windows 固定组预算已满足，ACE 未闭合，Q0 暂不合回 master。分支 codex/q0-tests 的原始材料按 q0-tests 在途登记保留，合并时核对并清理。

### ACE 剩余 8 项闭合与执行优化（2026-12-14）

基于 06bca95f50 继续推进 Q0-04，未降低断言要求或删减原始语料，完成 8 项剩余 ACE 失败闭合与系统性耗时优化：

1. **8 项剩余失败闭合**
   - **7 项 PLAN-1317 退役引擎测试**（`tests/conformance/tests/governance.rs`、`tests/conformance/tests/host/language_conformance.rs`、`tests/conformance/tests/host/semantics_protocol.rs`）：对 `M1_BASE_SUITE` / `PROBE_ADAPTER_V1` 等冻结历史语料精确校验 PLAN-1317 退役拒绝错误码与行分母（例如 42 活体 PASS + 29 `avm` 退役 ERROR + 26 `a2r` 退役 ERROR），同时由现役 `ace-m1-entry`、`ace-m2/cover-977` 与活体引擎接替覆盖正确执行、负控、金样漂移及只生成不执行，保留原 `ace-document-base.suite.ad` 迁移清单校验。
   - **1 项 AP-11 / PLAN-1318 语料清单**（`tests/conformance/tests/host/source.rs`）：适配 `crates/auto-lang/test/cases/language`（46 个 `.case.ad` / 23 类）、`stdlib/auto` 门槛（`>= 80`）、已退役 VM 路径（`retired-plan-1318`）与 `moved-external` 锚点，保留 AP-11 `oracle=none` 与负控检查，更新 `docs/reports/plan827/inventory.json`。

2. **ACE 执行优化**
   - **`fixed-http` 串行策略复核与恢复**（`.config/nextest.toml`、`.config/nextest-full.toml`、`.config/nextest-t3.toml`）：初版尝试将使用 `127.0.0.1:0` OS 临时端口的 ACE HTTP 测试排除出 `fixed-http`，复核确认该调整与 `AGENTS.md`（保留 HTTP 原串行资源组约束）冲突；合入 `master` 前已在三份配置文件中统一恢复 `filter = "test(/http/)"` 串行策略，并依托其余优化使 `ace-workspace` 在串行 HTTP 下仍可稳定于 ~20 分钟内完成（低于 1,800 秒截止）。
   - **标准库闭包裁剪与语法/存储缓存**：`crates/source-query/src/modules/packages.rs` 对 `std.*` 输入做传递闭包裁剪（`assemble_stdlib_sys_inputs` 保留 `sys_seeds` 维持 PLAN-973/1147/1224 平台车道契约，同时裁掉未用 aggregates 模块）；`crates/core/src/source/packages/binding.rs` 为冻结 `STDLIB_PACKAGE` 增加线程局部解析缓存；`crates/a2x-store/src/modules/packages.rs` 用 `HashMap` 替换 O(N²) 起源查找并消除 `cold_family` 二次 SQLite 读盘。
   - **拆分长尾单测与去重**：`crates/av/tests/cases/stdlib_autodown_runner_1286.rs` 拆为 8 分片并附 `stdlib_autodown_1286_shard_coverage_exact`；`crates/av/tests/cases/wave9c_protocols_1279.rs` 拆为 7 项独立测试；`crates/av/tests/cases/stdlib_a2c_a2ts_1256.rs` 消除第 2–4 批重复 AV 编译执行。
   - **测试档热点内核与池隔离**：`Cargo.toml` 沿用 `ace-syntax-runtime`/`image` 先例，为 `ace-av-core`、`cranelift-{codegen,frontend,module,object}`、`regalloc2`、`sha2`、`blake3` 开启 `opt-level = 2`；`.config/nextest-full.toml` 为短墙钟/P90 控例（`combined_d3`、`batch_blocked_request_writer_is_deadlined_and_reaped`、`ace_m1_closures_source_suite_green`、`hang_hits_exec_deadline_as_error`）保留池独占；`crates/av/tests/p1007_event_ports.rs` `since_triggered` 改为 `saturating_sub`；`tests/conformance/tests/batch.rs` 在 `1s` 故障预算前预热 `batch-av` 可执行文件。

3. **实测汇总与环境归因**
   - **同口径 4 线程 `ace-workspace`（无外部抢占）**：由上轮 2,486.66 秒（1,826.28 + 660.38 两轮拼接、12 项失败）降至 **1,656.30 秒**，单轮完整执行 **6,258/6,258 全部通过（0 失败，排除 135 项），-33.4%**；其中累计执行时间 5,676.1 秒。
   - **最终代码 8 线程 ACE 全量尝试（运行期间宿主机存在外部 `forge-outputs`/`forge-player`/`age-asset` 并发构建）**：准备 215.37 秒；`ace-adapters` **129/129 通过（32.03 秒）**，`ace-batch` **12/12 通过（28.09 秒）**，`ace-facade` **247/247 通过（110.58 秒）**，`ace-workspace` **6,256/6,258 通过（1,765.83 秒，累计执行 10,037.7 秒；此前无外部抢占的 8 线程实测曾达 1,153.67 秒 / 1,473.94 秒）**，驱动总计 2,067.08 秒。2 项首次红均为外部负载导致的墙钟敏感项：`tls_sse_1195::v01_https_tls_rejections_and_cancel_a2r`（功能 PASS 但 12.021 秒 > 10 秒门，单线程重放 **8.700 秒通过**）与 `stdlib_sys_973::sys973_v03_process_spawn_capture_timeout_exit`（`ExecutionWall`；重放时外部 `age-asset` / `cargo check` 仍在运行，4.624 秒仍触及壁限）。按规范分别保留首次红、环境归因与重放记录，不将本次充作单命令整单全绿；合并 `master` 前须在无外部批量任务的静默窗口单实例复跑 `cargo t ace --run-prepared` 取得整单 0 失败收据。
   - **非 ACE 与预算检查（4 线程）**：`python -m unittest scripts/tests/test_fixed_groups.py` **119/119 OK**（42.66 秒）；热启动 `cargo t smoke` **4.277 秒**（≤10 秒）、`cargo t daily` **12.621 秒**（≤60 秒）、`cargo t` **10.491 秒**（≤60 秒）；`cargo t all --timings` **35/35 调度单元全部通过（0 失败）**，驱动耗时 622.919 秒（含 `Cargo.toml` 调整后 `auto-playground`/`auto-api-gen`/`auto-ace-config` 增量重编约 238 秒）。
   - **与 300 秒 ACE 目标的差额**：当前单轮已压至 ~19–27 分钟（8 线程无抢占 1,154–1,474 秒、4 线程 1,656 秒），仍高于 300 秒热启动目标 854–1,356 秒；剩余前十慢测集中在 `stdlib_autodown_runner_1286`（分片 0–4 共 77.6–147.2 秒）、`stdlib_a2c_a2ts_1256`、`wave9a`/`wave9b`/`wave9c` 与 `full_corpus_true_chain` 等反复调用外部 `rustc`/`cl.exe` 及 debug 编译的用例。

### 合并前最终独占窗口验收（2026-12-14，同步 PLAN-1348 后）

- **同步与基线对齐**：已将含 `PLAN-1355..1357` 与 `PLAN-1348`（`9e245a85ca`）的 `master` 无冲突合入 `codex/q0-tests`；恢复三份 `.config/nextest*.toml` 的 `fixed-http` 串行策略（`filter = "test(/http/)"`）；刷新 `crates/auto-lang/test/cases/ace-m2/aac-baseline-1044/contract-profile.tsv` 中 `hir.rs` / `mir.rs` / `grammars/auto-source.at` 3 项基线哈希与 `crates/auto-lang/test/cases/ace-m2/m2-cert-985/ab-obligations.tsv` 第 151 行 `F-11`（`docs/specs/ace-migration/m2-age.md:6177fe7bc1122e08`，对应 `PLAN-1348` 增补 §26）。`python -m unittest scripts/tests/test_fixed_groups.py` **119/119 OK**（46.153 秒），`obligation_ledger` + `aac_baseline` **16/16 PASS**（0.450 秒）。
- **独占窗口 ACE 全量四联执行**（宿主机无外部 Rust/Nextest/MSVC 竞争，`NEXTEST_TEST_THREADS=6`，`OMP_NUM_THREADS=1`、`MKL_NUM_THREADS=1`、`OPENBLAS_NUM_THREADS=1`；`Preparation: 1087.341s`、`Driver: 1399.413s`、`gate_passed: True`，**6,680/6,680 全部通过、0 失败**）：

| 调用组 | 选中 | 通过 | 失败 | 条件排除 | 未执行 | 执行墙钟 (s) | 调用总耗时 (s) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `ace-workspace` | 6,292 | 6,292 | 0 | 21 | 0 | 1,197.15 | 1,263.12 |
| `ace-adapters` | 129 | 129 | 0 | 6 | 0 | 17.30 | 18.33 |
| `ace-batch` | 12 | 12 | 0 | 0 | 0 | 17.67 | 18.84 |
| `ace-facade` | 247 | 247 | 0 | 5 | 0 | 63.93 | 98.88 |

- **非 ACE 最终门禁（`NEXTEST_TEST_THREADS=4`）**：热启动 `cargo t smoke` **2.626 秒**（2 通过 / 0 排除，≤10 秒）；`cargo t daily` **9.006 秒**（87 通过 / 0 排除，≤60 秒）；默认 `cargo t` **7.326 秒**（87 通过 / 0 排除，≤60 秒）；`cargo t all --timings` **35/35 调度单元全部通过（1,622 通过 / 14 排除，0 失败）**，驱动墙钟 **184.183 秒**。
- **暂存证据清理**：按 `AGENTS.md`（merge 即全删）规约，`D:/autostack/plan-artifacts/q0-tests/` 在合并收尾时整目录删除（无保留持有），并同步更新 `D:/autostack/plan-artifacts/.retention/policy.json`。
