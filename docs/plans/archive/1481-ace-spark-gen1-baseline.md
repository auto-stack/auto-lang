---
plan_id: PLAN-1481
status: archived
feature_name: ace-spark-gen1-baseline
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1448, PLAN-1449, PLAN-1455, PLAN-1467]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary, auto-ac/aac-hosted-profile]
current_step: 6
total_steps: 6
---

# [PLAN-1481] Spark ARM64 同源基线与 Gen1 全链分段计量

## 0. 变更摘要

建立两个方向唯一使用的复跑入口。先按当前实现复建两种公开模式，测一次真实 AACE 修改到首个结果、一次制备到整批结束的等待时间，再解释哪些工作值得减少。

## 1. 目标

- 把制备器构建、Gen1 制备、用 Gen1 编译、用户程序执行和父侧确认分开计量，同时保留整轮墙钟。
- 输出可复跑样本、基线噪声、热点上界和后续筛选阈值。首案不改优化级、寄存器分配器、缓存命中策略或默认路线。

## 2. 架构方案

在 `tests/aac-gen1/examples/gen1-cycle.rs` 新增显式实验入口，调用正式工具和现有校验器。保留未经详细插桩的对照。用本次运行 ID 关联制备收据、进程、函数和对象。采样输出只到 P，不写回正式产物或给缓存增加信任。

## 3. 技术栈

Rust workspace、Cranelift 0.126.2 / regalloc2 0.13.5、AArch64 ELF、LLD、Linux 进程与内存计量。优化档制备器负责两路，debug 为直接 AC，release 为 A2R → rustc opt-level=3。保留断言、溢出、trap、能力、期限与资源预算。

## 4. 需求分析与背景调查

[专项路线与依赖](../../design/strategy/v06-ace-performance-roadmap.md#order) · [测量约定](../../design/strategy/v06-ace-performance-roadmap.md#measure) · [Cranelift 专题](../../design/strategy/ace-cranelift-optimization.md) · [仓库总览](../../specs/overview.md) · [Gen1 交付合同](../../specs/auto-ac/aac-service-boundary.md)。代码审计基面 `master@595d7013f1`，仅本仓 Spark Linux ARM64。生产默认 RACE，显式 AACE。M6 同文件改动串行对齐，不改变 M6～M8.5 签收或现有认证。

- [审计表](../../design/strategy/v06-ace-performance-roadmap.md#audit)分列 1448 探针、[1449 指南 §6](../../guides/gen1-build-modes.md)、1455 和 1467。前置已交。22.04 / 68.85 s 为历史强冷中位。17.226 / 72.333 s 是 M5 候选复建，均不能代替当期结果。
- `tests/aac-gen1/src/lib.rs::prepare_direct_debug` 用 `a2r_emit_ms` 记四段合计。`direct_ac.rs::build_direct_ac` 的 `lower_emit_link` 覆盖子段。`tests/aac-syntax/src/native.rs` 嵌入模块。只计修改后的制备命令会漏算 Cargo、工具重装与首次验证。
- [Design 78 §2.2](../../design/78-v06-aace-and-product-architecture.md#m4-gen1)与[后端路线 §5.4](../../design/strategy/auto-native-backend-evolution.md#ace-perf-metrics)要求实际路径。`gen1-worker.rs` 在 Spark 明拒工程请求。工程到事件、Worker 单文件到原生结果、直接 AC 工程到 ELF 各报实际覆盖。

## 5. 详细设计

1. **固定输入。** 从专树干净提交生成有序清单，锁工具摘要、CPU/频率策略、并发、运行库、环境、模块闭包、模式、预算、用例、期望和缓存初态。各轮记录实际运行工具与 ELF 摘要、实际 ISA 配置。验证集与计时器编译成本另报。固定的外层计时器只调度。每次启动新构建的制备与准入子进程，核其当前可执行件摘要和内嵌的 `compile_fingerprint()`。不得让修改前启动的驱动代为制备或准入。
2. **真实编辑。** 对 `aac/semantics/numeric_literal.at::radix_digit` 的十进制分支做等价函数体修改，如把 `c - 48` 拆成局部值再赋给 `value`。证明该分支被 `81 - 38` 触发、输入和原始 MIR 已变。若降级后完全相同，先换可观察的等价控制流改写并重新冻结。每轮从已核的相同初态出发，在独立缓存根预热原版，编辑版首次制备必须未命中。分开测撤销命中与已见编辑重放，不能反复 A↔B 只计双命中。每次编辑和撤销均从写入前开始，计受影响制备器、Worker 等重编与重新装配。新进程核源码指纹、实际 ELF 与返回 43 或 `missing_name` 的准确拒绝。另以隔离夹具变更 `semantic_driver.at::diagnostic_name` 的诊断标记验证旧件会被识破，随即恢复原字节。不得将变异件纳入性能样本或提交。
3. **阶段。** 在 `crates/native/src/linux_lang.rs::build_stdlib_ac_linux_inner` 保留 `DirectAcTrace` 原口径。拆装配、check、整模块 lowering、authorize、units_admit（逐定义降级、扫描、可达裁剪、布局、接口）、emit、link、发布与锁等待。记录各层输入、访问、存活、复制字节和次数。`closures_lower.rs::emit_admitted_for` 分列 ISA、ObjectModule、Context、FunctionBuilder、CLIF、define_function、finish、emit 与后续写盘，包装和 shim 另列。
4. **避免误归因。** 锁定版 `cranelift-object` 的 `define_function_with_control_plane` 同时执行 `ctx.compile` 与重定位、入对象。诊断轮用 `cranelift_codegen::timing` 每线程采集 compile、vcode_lower、regalloc、vcode_emit 等嵌套区间，其中 compile 包含验证、优化和 ISA 编译。单报 VCode 降低、分配和编码，显式分离或标明外部的参数应用、重定位、对象定义和未覆盖时间，不能把 compile 全算机器码或把残差全算对象。不重复编译。校核真实采样非空，不能以整个 define_function 代替机器码。恢复原 profiler，另测开关开销。精细计数与主计时分轮。
5. **消费。** 分解 `tests/aac-gen1/src/bin/gen1-worker.rs` 中准入、编译到 ABC、Bridge 对象、链接、执行及父进程判定。保留预算和随机 nonce。按[测量约定](../../design/strategy/v06-ace-performance-roadmap.md#measure)报 CPU、整树峰值与采样误差、磁盘、各缓存层、对象和 ELF。对子进程短于采样周期、缺失读数、并行重叠与无法解释的差额单列。不能以父 RSS 冒充进程树峰值。
6. **统计与交付。** 两模式同一输入先强冷、同根命中，再编辑、撤销与重开。主对照固定默认 debug。重复 A/A（两轮使用独立且同初态的缓存）后取各主指标两轮差和组内离散度建立噪声区间，冻结后续 D/B/M 的重复次数、权重、主指标、回退限和无效样本处理。按关键路径可消除时间与可释放驻留量排序交 1482、1483 和 1490。报告写入本案与路线，夹具和命令随仓交付。

### 规范增量

无。仅增加显式观测与验证入口，不修改清单格式、消费准入、公开 flag 或执行语义。复跑说明另入 `docs/guides/gen1-build-modes.md`，更新路线进度。

## 6. 测试设计

以下为在专树使用的验证方案，实跑与平台排除见 §7 及 §9。按[指南 §2–3](../../guides/gen1-build-modes.md)准备 P、绝对 LLD、runtime-dev、优化制备器与同父 `debug/release`。干净树构建工具时显式追加 `--bin ace-aac-bridge`，再剥调试信息。M35_RUNTIME_DIR 指向同一 ARM64 runtime-dev 目录，按样本准备对应文本库。T-02 交付下列新 example，T-03 补全计量。

~~~bash
set -e
export M35_RUNTIME_DIR="$PWD/target/aarch64-unknown-linux-gnu/runtime-dev"
cargo build --offline --locked --release -p ace-aac-gen1-conformance --example gen1-cycle
(ulimit -s 32768 && target/release/examples/gen1-cycle --suite baseline --root "$P/cycle")
for mode in debug release; do
  export AAC1053_GEN1_DIR="$P/$mode" ACE_GEN1_MODE="$mode"
  cargo test --offline --locked -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 --test spec_param_hir -- --test-threads=1
  cargo test -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend m4::checked_events -- --test-threads=1
done
cargo test -p ace-native --test spark_runtime_1404 -- --ignored project_entry collection_ownership collection_error_cleanup --test-threads=1
cargo t ace-native ace-aac-gen1 ace-aac-bridge ace-aac-frontend
~~~

| 编号 | 入口与输入 | 须实际观察 |
|---|---|---|
| V-01 · AC-01 | 基线、强冷、同根命中、重启、交换模式/旧件，核 `mode_diff.rs` 与 Worker | 14、257（核完整载荷）、43、17、42 的报告、ABC、独立 AV 值和原生值一致。`missing_name` 首诊 `bind.unresolved 0 23..35` 无 ABC，除零 trap、冷建缺权限、坏件无回退，恢复后 42 |
| V-02 · AC-01/02 | 编辑、撤销、故意使用旧制备器/准入器或 Worker、错诊断标记和取消 | 新旧指纹更替，旧件在准入或独立断言被捕获，无半成品，撤销复建原闭包并验结果。比较源码前后哈希，保留首败 |
| V-03 · AC-02 | `run_events_project` 同名包/别名正反例与 Counter，`spark_runtime_1404::project_entry` 和集合用例 | 工程冲突两处定位、Counter (7,7)→(12,5)，另测直接 AC 单文件工程入口 42、集合清理。工程计时从写入前到解析及 AV 断言后，独立标出新临时目录与各层复用。另补跨模块和数值循环夹具，分列生产者与未支持项 |
| V-04 · AC-03 | 观测开关、已知嵌套计时、删一阶段、重复 Worker、造空样本、截断进程树 | 错误记账被拒，计数与实际发射及链接输入对账；精细观测关掉后复核主计时与行为相同，记录开销差 |

固定组覆盖 native、Worker、Bridge 与事件消费。触及共享降级再加 `ace-lowering` 与实际下游。组和显式 Spark 入口分别核数。按[共同工作流](../../design/strategy/v06-ace-performance-roadmap.md#workflow)记录平台排除，不能以零选中或包装退出码判通过。

## 7. 验收标准

- AC-01 · work · V-01/02 全部独立预期一致，误接纳、错误回退、错误发布各 0。两模式都以当前工具通过。故意错件、错值与错位置均能触发拒绝。
- AC-02 · work · V-02/03 两模式每组强冷、命中和批量各 ≥3 个有效样本，成功、拒绝及撤销各 ≥10 个编辑样本，列 P50、P90、范围及失败。至少 1 个真实多模块工程、1 个直接 AC 工程入口，所有覆盖项均能追溯到生产者与终点。全链计时包含必要重编。
- AC-03 · work · V-04 每个实际阶段都有计时或明确跳过原因。串行父区间按互斥子段、残差和舍入误差对账，重复累计为 0。每层缓存分母、在途字节、进程树峰值与限制齐全。交一张噪声与[阈值冻结表](../../design/strategy/v06-ace-performance-roadmap.md#gates)，至少两项瓶颈假设有数据支持或被排除。无需首案提速。
- AC-04 · review · 独立按 §6 分辨真实成功与错误对照，漏项、债务、告警和 Spec 影响有结论，未闭阻断为 0。
- AC-05 · merge · 冻结并集、主线落点与归档可追溯，核清证据和目录，未知残留为 0。

### 执行记录

T-01 · Spark NVIDIA_DGX_Spark ARM64，专树 `~/autostack/.wt/lang-1481/auto-lang`、`plan-1481-dev@ce746efe05`，兄弟 auto-down detached ec81459e1b，P 已登记。按指南 §2–3，offline locked、jobs=12、栈 32 MiB，runtime-dev、dev 工具、优化制备器用时 1.411/42.629/65.513 s。剥调试 Worker/Bridge 的 SHA256 前缀 3034d23e1db5/a7ec97f4bda4，制备器 f9906d313dde、集合库 da6dbc04234b、LLD d15019606d78。原件 `--mode debug|release --cold --cache-dir "$P/pre/cache" "$P/pre/$mode"` 收据 23.290/70.340 s，前者 lowering/authorize/units_admit/emit/link 为 2764/2/13800/2734/332 ms，后者 rustc 60818 ms。单次走查不算 A/A。独立 abc-av-run 补核 17、42 的 280/210 B，SHA256 68ba81488cb4/585f4752cf13。沿用 spark_gen1 的 14、257、43、首诊与 trap、6 s Worker 上限、原 capability 与预算。编辑原文先备份到 P，仅匹配预期字节才还原，重编核原指纹。

T-02 · 驱动、工程夹具、独立 AV、Worker 与计量在专树 aaa5c24c9c。首轮手工试制漏建父目录，明确拒绝后建立目录重试。工程 events 8 项 13.004 s，直接 AC 11 项 1.118 s。首次 controls 在 wrong-label 因仅匹配 stderr 误报，实际 stdout JSON 为 `unexpected report "ERROR bind.unresolved.marker 0 23..35"`。6778deb8a3 改核 JSON、错误类别和退出码。重放 controls 248.747 s 通过。十进制 8→7 隔离见证返回 34，真实编辑前后原始 MIR f1cfab805aa0→8bd007c4fc99，指纹 ba2dc3802592→e21da5356d，独立 AV/Worker 得 43，拒绝位置不变。标记变异 af260fb73091，错标签、旧准入器、命中旧制备件、旧 Worker 依次以错误报告、源码指纹两次、Worker 摘要各 rc=1 拒绝。缩权拒绝 platform.file，取消 rc=−9 无输出和缓存条目，隔离一处隐藏暂存，同根重试得到原 ELF f78f17e260c2 与 42。每轮还原后核原指纹。7326781a6b 补故障自动复建、AV 锚点、跨轮身份和指南。

T-03 · V-04 真实关/开原生计量 ELF 相同。计量样本独立，禁止把 `env_scan` 与其父段相加。Python 自测 `meter.py --self-test` 0.233 s（非主线程子进程及取消、截断等负控），`account.py TRACE RECEIPT` 0.040 s（删 regalloc 拒绝），`summary.py --self-test` 0.044 s。最初 10 ms 周期下短身份命令 90/100 次未取到有效 RSS，前 10 ms 加密至每 1 ms 后 100/100 有效。固定组已 `--list`、`--select-only` 核五组。等同机 136 s，7326781a6b 下 `cargo test --offline --locked -p ace-native --lib --no-run` 与 `-p ace-aac-gen1-conformance --example gen1-observe|gen1-project-cycle --no-run` 准备 41.242/19.426/2.778 s，逐例 --exact --test-threads=1 含启动各用 4.81/79.94、1.80/0.90、1.39/1.09/1.02 ms，7/7。主机运行的显式制备、性能活动和日常测例分列。

T-04 · 冻结 7326781a6b，按指南 §8 执行 `--phase batches --round 1..3`（每轮两模式）、`--phase edits --mode debug|release --round 1..5`，`--phase controls` 复核。每轮 A/B 或 B/A 交错，每个场景等权逐项报，五例/全批、成功/拒绝不混合。强冷为整批首段。失败保留并按整轮复验，不以超时或慢值选样。初次计量的对账失败、修复与复验见下文。

### T-04 · 冻结样本与归因

7326781a6b 第一个批次的冷建视图复制了所有子步骤，54.922 s 时被负残差拒绝。用真实收据验证只取第一步，通过，再灌全步触发拒绝 0.43 ms。修复后以 `eb9344fbb6` 重新冻结。首次长任务在 B 组中途收到终止信号（rc=143，根未完成），整轮排除。新根全部重放。2026-12-26 15:14:43～16:39:03 +0800 在同一专树依次执行指南 §8 的 `--phase batches --round 1..3`、各模式 `--phase edits --mode "$mode" --round 1..5` 和 `--phase controls`，每次新根。最终控制用时 244.628 s。全部退出 0，源码原字节与干净状态复验通过。

`python3 -B tests/aac-gen1/examples/gen1-cycle/summary.py "$P"/batch-q{1,2,3} "$P"/{debug,release}{1,2,3,4,5} "$P"/controls` 通过，241 行，排除控制 81 行，160/160，冷建嵌套 12，独立父区间 148，正式轮无失败或剔除。stats.json SHA256 `586da2ef7409589081b76e14942573ab8421f875574567dd27bf94eb5544ef78`。rustc 1.100.1，源指纹 ba2dc3802592dd，原版两路 Gen1 BLAKE3 前缀 f78f17e260c2ab / 4f35c5af66317d。Worker 627bb045b10e56，Bridge b109e30cac8f0b。各根清单逐项相同。制备器、观测器、工程程序、Worker、Bridge 的 SHA256 前缀依次为 5cfea837、281c8f60、2124c19b、e1eaf63a、3801c5f8。

- 784 个计量命令共见 4,272 个进程实例、417,632 次采样，读数竞争 517 次，最大间隔 28.129 ms。所有终态独立核对。共享页重复、短于采样窗口子进程漏记、父进程执行前继承页无法消除。CPU 与 I/O 分列至子命令，进程内细分只计墙钟。受测树从实际调度的子命令起算。各阶段时间不可再与自身子项相加。覆盖和开销差见下。
- 每模式 6 强冷绕开命中，6/6 无编辑重开命中，20 次从原件缓存副本开始的首次编辑均未命中，20/20 撤销命中。每次先核原件，另行重放已见编辑命中 1/1。命中实际跳过三项生成阶段。无函数缓存、无持久工程缓存。release 使用隔离 rustc 增量目录，命中率不可见，首次成功编辑的 rustc 编译链接中位 67.502 s。原件 debug/release 的 ELF、.text、同等去调试 ELF 分别为 13,368,064 / 11,024,340 / 12,072,384 B 和 9,921,376 / 4,392,252 / 5,811,008 B。
- debug 冷建收据中位 23.340 s，装配/检查/闭包对照 7/3198/21.5 ms，整模块降级/授权/准入/发射/链接 2577.5/2.5/13797.5/2917/372 ms。release 收据中位 74.863 s，Gen0 检查/A2R/rustc 3213/6372.5/64960.5 ms。各项独立取中位，舍入和剩余由逐行对账约束。debug 的 a2r_emit_ms 和 rustc_link_ms 分别复用四段合计与链接，禁止重复计入。
- 详细原生样本 `58ec67eac0ac47258b4a61f186221313-control-0-debug-on`。全段 21034 ms，环境查询 21729 次、访问 74573928 个体与 5405262582 个表达式，整模块 2672 ms、逐函数 13867 ms。定义顺序检查 12063480 行仅 20.89 ms，逐定义查找 5891028 行 16.03 ms。逐函数降级 14279 ms，可达裁剪 106.39 ms 含 clone 29.82 ms，布局 656.02 ms，接口 213.21 ms。环境遍历优先于优化定义名称查找。3,432 个函数准入后发射 2,373 个，ISA 读回全部 none + backtracking，非 PIC，验证启用。两次裁剪合计输入 5805、保留 4746，克隆结构估计 60689116 B、单元同驻估计 68390146 B，不等于分配器所见字节。
- ISA/ObjectModule/Context/FunctionBuilder 1.83/0.40/0.53/0.06 ms，CLIF 127.59 ms，define_function 2394.81 ms 含 compile 2367.86 ms。verifier 647.39 ms，VCode 降低/分配/编码 209.11/1111.22/168.97 ms。参数应用、重定位和定义等未再拆开的差额 26.95 ms。finish/对象编码/包装/对象写盘/LLD 执行 7.64/19.27/0.05/29.76/136.52 ms。机器码 10859584 B、函数对象 19429176 B，加 support 与 shim 共 2375 个对象 19436744 B，另 1424 B wrapper，2376 份在途输入和写盘同为 19438168 B，运行库另计 12855630 B。按此数量级，单独复用 ISA 或 Context 无法解释秒级收益。
- 关/开详细原生观测的制备墙钟 20.085/24.812 s，ELF 相同。差 4.727 s 包含机器波动，仅作扰动观察。Worker 43 的关/开总毫秒为 debug 2730.7/2764.3、release 1929.0/1934.2。开时子段按 debug/release 对照，准入 1344/1312、生成 ABC 756/29、Bridge 31/31、链接 60/62、原生执行含启动 2.6/5.3、Worker 其余 444/385、IPC 等 18/6、父侧准备 105/101、父判定约 0.3/0.3 ms。ABC/对象包/ELF 两路均 210/6888/3800 B。独立纯编译 43 中位 754.3/26.2 ms。不得免准入换取提速。每个成功值核独立 SHA256 与 AV，对 Worker 另核载荷与同源 ABC，首诊、除零和取消不计作成功。多模块同名导入与 Counter 止于事件与 AV，工程到原生结果只由直接 AC 见证，Worker 的 Spark project 仍拒绝。

**计时和资源**

每格四值依次为 P50、P90、最小、最大。墙钟与 CPU 单位为秒。RSS 列为进程树采样峰值中位与 P90，随后是内核单进程高水位中位，单位 MiB。磁盘列为 wait4 输入/输出块数中位。冷建已含在重建整批中。

| 模式与场景 | n | 墙钟 | CPU 中位 | RSS | I/O | 进程外剩余 ms 中位 |
|---|---:|---|---:|---|---|---:|
| debug/batch | 6 | 54.172/57.148/51.021/57.148 | 53.825 | 1575/2375/1575 | 0/264448 | 4.453 |
| debug/cold | 6 | 23.522/27.719/21.569/27.719 | 23.566 | 1575/2375/1575 | 0/263728 | 0.703 |
| debug/edit_refusal | 10 | 32.025/36.488/28.230/37.651 | 47.405 | 1621/1622/1575 | 0/823848 | 39.184 |
| debug/edit_success | 10 | 31.932/34.397/30.004/34.815 | 47.841 | 1622/1622/1575 | 0/824008 | 38.814 |
| debug/hit | 6 | 0.176/0.212/0.173/0.212 | 0.200 | 82/82/82 | 0/136680 | 0.517 |
| debug/project | 10 | 13.985/14.024/13.894/14.043 | 13.608 | 80/80/80 | 0/238648 | 1.242 |
| debug/pure | 6 | 5.060/5.138/4.991/5.138 | 4.948 | 77/77/77 | 0/184 | 2.701 |
| debug/undo_refusal | 10 | 11.085/11.681/10.885/12.034 | 25.736 | 1622/1622/1393 | 0/696916 | 42.949 |
| debug/undo_success | 10 | 11.157/11.525/10.969/11.606 | 26.439 | 1621/1622/1393 | 0/696832 | 38.022 |
| debug/warm_batch | 6 | 29.350/29.611/29.067/29.611 | 28.926 | 160/160/116 | 0/720 | 3.497 |
| release/batch | 6 | 87.195/92.942/81.708/92.942 | 87.039 | 2988/2996/1807 | 16/457672 | 3.862 |
| release/cold | 6 | 75.059/80.712/69.792/80.712 | 75.255 | 2988/2996/1807 | 16/456952 | 0.567 |
| release/edit_refusal | 10 | 85.519/102.057/80.595/103.346 | 104.495 | 3002/3006/1814 | 8/1.36242e+06 | 43.193 |
| release/edit_success | 10 | 88.127/94.355/80.433/99.418 | 103.563 | 3000/3005/1814 | 16/1.36249e+06 | 44.272 |
| release/hit | 6 | 0.186/0.194/0.174/0.194 | 0.247 | 78/79/78 | 0/129920 | 0.569 |
| release/project | 10 | 1.522/1.693/1.477/1.828 | 1.164 | 77/77/77 | 0/238648 | 1.163 |
| release/pure | 6 | 0.779/0.801/0.731/0.801 | 0.734 | 74/74/74 | 0/184 | 3.000 |
| release/undo_refusal | 10 | 11.239/12.583/10.761/15.276 | 27.619 | 1620/1621/1393 | 0/690504 | 38.185 |
| release/undo_success | 10 | 11.886/13.911/10.408/15.105 | 28.114 | 1620/1621/1393 | 0/690480 | 45.211 |
| release/warm_batch | 6 | 12.007/12.218/11.797/12.218 | 11.657 | 127/147/110 | 0/720 | 3.404 |

**准备与制备**

从真实写入到最终断言，以下各子段为独立中位，单位秒。子段中位数不相加。最后一列为轮末缓存逻辑大小中位。

| 模式与场景 | 制备器及观测程序重编 | Worker 重编 | 剥符号 | 指纹 | 制备进程 | Worker 到判定 | 缓存 MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| debug/cold | — | — | — | — | 23.522 | — | 12.765 |
| debug/edit_refusal | 4.311 | 3.971 | 0.057 | 0.013 | 20.940 | 2.578 | 25.530 |
| debug/edit_success | 4.342 | 4.006 | 0.056 | 0.014 | 19.693 | 2.734 | 25.530 |
| debug/hit | — | — | — | — | 0.175 | — | 12.765 |
| debug/undo_refusal | 4.250 | 3.937 | 0.055 | 0.013 | 0.187 | 2.593 | 25.530 |
| debug/undo_success | 4.270 | 3.911 | 0.055 | 0.012 | 0.184 | 2.760 | 25.530 |
| release/cold | — | — | — | — | 75.058 | — | 9.468 |
| release/edit_refusal | 4.825 | 4.215 | 0.058 | 0.014 | 74.545 | 1.855 | 211.930 |
| release/edit_success | 4.381 | 4.174 | 0.059 | 0.014 | 77.606 | 1.973 | 211.930 |
| release/hit | — | — | — | — | 0.185 | — | 9.468 |
| release/undo_refusal | 4.685 | 4.296 | 0.059 | 0.015 | 0.203 | 1.859 | 211.930 |
| release/undo_success | 4.942 | 4.439 | 0.060 | 0.015 | 0.200 | 1.989 | 211.930 |

**工程与批量**

含制备和暖批的前五例分别独立取点，单位秒。

- debug/batch · 38.208/41.599/35.400/41.599

- debug/warm_batch · 13.821/13.975/13.665/13.975

- release/batch · 84.863/90.576/79.372/90.576

- release/warm_batch · 9.734/9.854/9.543/9.854

工程场景各 10 次，单位毫秒。事件链编译列是实际 Gen1 子进程，执行列为 AV。直接 AC 编译列到链接发布，执行列含进程启动。冲突在诊断处截止。

| 生产路径 | 墙钟 | 编译中位 | 执行中位 |
|---|---|---:|---:|
| debug/events/abc_recovery | 1689.610/1692.089/1676.851/1693.538 | 1689.326 | 0.036 |
| debug/events/body | 1683.028/1690.483/1676.454/1698.881 | 1682.653 | 0.037 |
| debug/events/cold | 1699.150/1706.993/1688.210/1708.351 | 1689.815 | 0.236 |
| debug/events/conflict | 960.439/970.900/958.314/971.615 | 960.212 | — |
| debug/events/counter | 1519.272/1528.098/1511.129/1530.671 | 1518.891 | 0.050 |
| debug/events/reopen | 1691.079/1696.057/1677.985/1697.391 | 1690.797 | 0.031 |
| debug/events/signature | 1776.698/1784.600/1767.826/1790.470 | 1776.361 | 0.043 |
| debug/events/undo | 1688.022/1698.342/1679.047/1698.374 | 1687.607 | 0.044 |
| debug/native/body | 81.150/83.614/77.442/84.243 | 78.860 | 2.218 |
| debug/native/cold | 104.965/107.965/97.375/112.299 | 102.338 | 1.990 |
| debug/native/collection_error_cleanup | 119.492/131.136/115.801/133.531 | 89.261 | 29.290 |
| debug/native/collection_ownership | 117.442/120.159/113.696/128.401 | 87.032 | 29.263 |
| debug/native/elf_recovery | 81.191/88.957/77.371/89.812 | 79.129 | 2.236 |
| debug/native/numeric_calls_10000 | 87.894/107.109/78.550/107.599 | 79.131 | 2.436 |
| debug/native_entry | 80.107/86.315/77.115/89.693 | 78.294 | 2.193 |
| debug/native/reopen | 80.663/83.235/76.789/84.167 | 78.410 | 2.110 |
| debug/native/signature | 80.781/83.291/76.941/85.744 | 78.766 | 1.980 |
| debug/native/text_collection_128 | 119.054/128.034/114.589/131.432 | 89.183 | 29.260 |
| debug/native/undo | 80.598/83.204/77.620/86.581 | 78.563 | 2.162 |
| release/events/abc_recovery | 37.514/40.175/23.387/52.783 | 37.206 | 0.031 |
| release/events/body | 37.447/49.016/23.292/51.054 | 37.124 | 0.031 |
| release/events/cold | 37.934/45.668/31.481/60.164 | 30.535 | 0.219 |
| release/events/conflict | 22.737/27.585/15.206/28.047 | 22.608 | — |
| release/events/counter | 24.805/38.861/24.581/39.581 | 24.558 | 0.037 |
| release/events/reopen | 30.905/40.246/23.421/49.694 | 30.522 | 0.031 |
| release/events/signature | 38.649/39.295/24.558/39.623 | 38.332 | 0.034 |
| release/events/undo | 36.901/40.198/23.679/47.206 | 36.616 | 0.031 |
| release/native/body | 84.265/91.915/79.002/101.271 | 81.230 | 2.393 |
| release/native/cold | 104.188/113.720/98.140/117.241 | 102.380 | 2.217 |
| release/native/collection_error_cleanup | 120.031/133.788/117.951/143.470 | 89.441 | 29.628 |
| release/native/collection_ownership | 119.846/125.473/115.136/146.229 | 89.812 | 29.266 |
| release/native/elf_recovery | 80.771/96.750/79.211/109.133 | 78.436 | 2.348 |
| release/native/numeric_calls_10000 | 86.870/104.367/81.015/105.018 | 79.130 | 2.226 |
| release/native_entry | 82.214/92.468/79.055/107.127 | 79.939 | 2.275 |
| release/native/reopen | 82.553/88.197/79.295/99.858 | 79.782 | 2.334 |
| release/native/signature | 81.899/94.772/80.340/103.463 | 79.841 | 2.267 |
| release/native/text_collection_128 | 119.250/136.263/115.784/145.342 | 89.238 | 28.960 |
| release/native/undo | 82.010/87.937/78.997/96.195 | 79.652 | 2.220 |

**A/A 波动**

按同组序号配对。以下为 B 相对 A 中位与 P90 变化、两组较大相对中位绝对偏差，单位 %。峰值采用同刻进程树 RSS。

| 模式与场景 | 墙钟 Δ50 / Δ90 / MAD | 峰值 Δ50 / Δ90 / MAD |
|---|---|---|
| debug/batch | +4.89/-2.50/1.69 | -0.00/+50.74/0.00 |
| debug/cold | +6.66/-5.07/8.37 | -0.00/+50.74/0.00 |
| debug/edit_refusal | -12.34/-3.09/10.99 | -0.03/+0.01/0.02 |
| debug/edit_success | +5.07/-1.20/3.23 | -0.01/-0.01/0.02 |
| debug/hit | +1.45/-6.30/2.63 | +0.12/+0.17/0.15 |
| debug/project | -0.00/+0.13/0.28 | -0.11/+0.16/0.10 |
| debug/pure | -0.60/-1.36/0.83 | +0.00/+0.00/0.00 |
| debug/undo_refusal | -0.75/-2.93/1.41 | +0.03/+0.03/0.01 |
| debug/undo_success | -0.05/+0.71/1.66 | -0.03/-0.01/0.03 |
| debug/warm_batch | -0.39/+0.69/0.74 | -0.04/+0.04/0.27 |
| release/batch | -7.41/-1.78/2.64 | +0.09/+0.17/0.15 |
| release/cold | -8.48/-1.70/2.97 | +0.09/+0.17/0.15 |
| release/edit_refusal | -3.15/-16.46/7.17 | -0.10/-0.10/0.06 |
| release/edit_success | -2.74/+5.37/3.76 | +0.01/+0.02/0.03 |
| release/hit | -0.76/-4.04/3.75 | +0.12/-0.10/0.24 |
| release/project | +0.66/+18.15/3.12 | +0.22/+0.03/0.22 |
| release/pure | -2.66/+0.90/4.18 | +0.00/+0.04/0.00 |
| release/undo_refusal | -9.95/-26.28/7.06 | -0.01/-0.08/0.04 |
| release/undo_success | -19.03/-15.22/9.13 | -0.06/-0.01/0.04 |
| release/warm_batch | -1.19/+0.44/1.16 | -15.80/-13.55/0.38 |

### T-04 · 接入与主线刷新

原树 eb9344fbb6，§6 显式构建与集成：dev/优化工具 4.730/1.202 s，debug/release 冷制备 25.566/72.247 s。两模式 `spark_gen1` 5/5 和 `spec_param_hir` 4/4（33.89+12.49 / 25.39+0.65 s，整命令 52.232/26.231 s）；`portable_frontend m4::checked_events` 各 12/12、过滤 147（31.28/0.74 s，整命令 83.526/0.993 s）；`ace-aac-bridge --test spark_hosted` 2/2，2.82 s，整命令 5.971 s。按 1449 §2.2 运行 `cargo test --offline --locked -p ace-native --lib --test spark_object_1390 --test spark_elf_1391 --test spark_runtime_1404 -- --test-threads=1 --skip audit1027_utf_02`，库 61 过、2 忽略、1 Windows SDK 排除，ELF 3 过 7 忽略，内层复跑 1 项不重复统计，object 5 过，runtime 12 忽略，整命令 13.750 s。显式 ignored 三项 3/3 过，过滤 9，整命令 0.656 s。全部 rc=0。

路线冻结表 de16043aad。格式检查只清理新增差异 b111a85365。同期 1476 更改 dev-dependency 与 Cargo.lock，1474 涉及 A2R、链接与宿主路径。执行前后检查两树干净、全组无链接，在专树 `git rebase master` 对齐 692c796e74，`git range-diff ce746efe05..b111a85365 692c796e74..0e50c7ab3b` 六项均等价（按序 ad203e9652、2fbb83e01f、f59a8ea078、950ad08423、8abfc22f28、0e50c7ab3b）。对齐后没有直接复用旧身份。新树 runtime-dev/dev/优化制备器/三个测量程序构建 0.138/16.402/46.683/2.218 s，独立同父 `$P/refresh/{debug,release}` 冷制备 22.544/75.133 s（debug 启用详细诊断）。新源指纹 591db9e8338c3586，键 bb009d19f53dfa1e / 9cf5a401f3693fc5，Worker 7305b24133c2。两路 ELF 各与原提交逐字节摘要相同。原生计数、ISA、radix_digit 原始 MIR 与 2373/2373 函数对象 BLAKE3 均相同。刷新仅验证候选兼容性，速度统计只属于 eb9344fbb6，不跨键混样，1482/1483 需复建当案对照。

刷新树 §6 全部适用集成 rc=0。两路新准入器均拒绝旧制备件（stale fingerprint）。`gen1-observe compile|worker` 每模式七例含拒绝与除零，28/28，Worker 开 trace，五个成功载荷、ABC、独立 AV 核齐。事件工程各 8 项 12.985/0.437 s，直接 AC 工程 11 项 1.054 s。两模式 Spark 5+4 例整命令 67.792/26.708 s，执行 34.30+12.46 / 25.90+0.62 s。事件各 12/12 过滤 147，整命令 56.227/0.998 s，运行 31.28/0.75 s。Bridge 2/2 整 5.790 s，Spark native 等价组同上数目与排除，整 12.945 s，显式三例整 0.663 s。对账反例 0.028 s。新增单测重编准备 0.166/3.334/2.735 s，运行 2.31/66.28/1.49/1.64/1.78/0.97/1.05 ms，各过。与 692c796e74 比较 rustfmt 增量为零（hir_adapter、closures_driver、closures_lower、link_driver 四文件原存量不扩散）。`git diff --check` clean，无新增编译告警，has_config_intrinsics 等原告警仍在。

## 8. 执行步骤

用户已确认本批计划，按[工作流](../../design/strategy/v06-ace-performance-roadmap.md#workflow)从最新已验 master 建 `~/autostack/.wt/lang-1481/auto-lang`（`plan-1481-dev`），登记 `P=~/autostack/plan-artifacts/plan-1481`。不得在树内创建链接。

- [✅] T-01 · work · 核 1449/1467 后的工具、`tests/aac-gen1/src/{lib,direct_ac}.rs` 和实际消费者。按 §6 复建原件，冻结样本、预算、对照和还原步骤（V-01，AC-01）。
- [✅] T-02 · work · 接 T-01，新增 §2 驱动，复用 `mode_diff.rs`、`spark_gen1.rs` 和工程入口，先跑编辑/撤销、错件与错误预期控制（V-01～03，AC-01/02）。
- [✅] T-03 · work · 接 T-02，在 §5 列出的 native、制备和 Worker 入口补可关闭的计时与资源对账，执行 V-04（AC-03）。
- [✅] T-04 · work · 接 T-03，执行 §6 全部适用命令，回放无详细插桩对照，更新指南与冻结表，提交覆盖、失败和归因明细（AC-01～03）。
- [✅] T-05 · review · T-04 后独立逐条复核 AC-01～03 和 §6 反例、实际消费者、未跑项、告警与规范增量，记录冻结提交和结论。修复退回原树重验（AC-04）。
- [✅] T-06 · merge · T-05 通过后复验冻结并集，核真实子项与批量回归到期，合回 master，更新本案[路线条目](../../design/strategy/v06-ace-performance-roadmap.md#order)、报告与适用 Spec，归档并按 guard 和登记清理专树、分支与材料（AC-05）。

## 9. 复审记录

`stage: new` · `PLAN-1481 r1` · `outcome: pass`（草案编制） · `next: work`（用户确认及前置满足后）。未执行、未复审，无性能结论。work 在 §7 追加命令、样本、首败、重试与排除，独立复审在此绑定提交、反例与处置。

### 执行交接

2026-12-26 用户确认 00e2119348 的 PLAN-1481～1492 r1。按 §8 先执行 1481，前置已核，主线 a60400b89f 含 M6 新交付，保留外部调用与既有准入。T-01 开始，性能结论待测。

`stage: work` · PLAN-1481 r1 · `outcome: pass` · 2026-12-26 · `~/autostack/.wt/lang-1481/auto-lang`，plan-1481-dev@0e50c7ab3bc0bf29149aacb355f15cadd69f86b5，基面 692c796e74、auto-down ec81459e1b。T-01～04 / AC-01～03 证据与排除见 §7。Spec 增量无。next independent final review T-05，T-06 负责冻结五组、平台替代、到期核对、落地和清理。

`stage: review` · `review_scope: final` · `outcome: pass` · T-05 / AC-04。独立复审人 `/root/review1481` 核冻结提交 0e50c7ab3b，文档提交 282099d9f4。复算 14 根、160 行、2,373 对函数对象，7 个 Rust 快测合计 0.087 s，3 个 Python 校验各 ≤0.246 s，10 个变异拒绝，真实消费者 8/8，工程 19/19。无新增 Spec 或未闭债务。见[复审](../../reviews/plan-1481.md)。next T-06。

### T-06 · 合入与清理

`stage: merge` · PLAN-1481 r1 · AC-05 · 2026-12-26。用户批准快照 00e2119348，专树及依赖见 T-01。独立复审见上。

主线整合后 1479 交付，引入 ARM64 零 CRT 异步端口，集合库与链接器发生变化。已将复审提交及指南的 1449 历史链接修正重放至 a8107d441b，8 项 `range-diff` 全等，交付候选 465368472a，独立复审人只读补核确认。集合运行库由 12,855,630 B 变为 12,821,470 B，源指纹仍为 591db9e8338c，debug/release 缓存键均换新。2373 个函数对象、原始 MIR 和 ISA 不变。debug Gen1 ELF 13,369,064 B（+1000），.text 11,024,228 B（−112），release Gen1 ELF 不变。正式计量不混入刷新样本。

最终 freeze 在专树全新目录 `$P/land` 复建，两路制备命令 21.012/70.673 s。两个模式各自 7 个纯编译和 7 个 Worker 正反例全过；事件工程各 8 项 12.709/0.467 s，另有 11 项直接 AC 工程共 1.141 s。Spark 5+4 例 53.770/26.634 s，事件各 12 例 37.960/0.991 s（过滤 147），Bridge 2 例 5.596 s。原生 Spark 等价验证 7.573 s，库 64 过、2 忽略、Windows SDK 1 排除，异步 1 过，ELF 3 过 7 忽略，object 5 过，runtime 12 忽略，另显式执行 project_entry、collection_ownership、collection_error_cleanup 三例 0.669 s 全过。新测试及原生侧账复验通过。

另复验非详细观测的强冷 debug（收据 25.082 s），ELF 与开启观测版本相同。同根 debug/release 命中收据 0.160/0.171 s，三轮 Worker 均为 42。脚本、原生日志与进程树输出在 P。测试前全机核占用，1479 和 UI-296 等待 16:57:14～17:00:25，UI-296 等待 17:06:07～17:06:42，PLAN-126 等待 17:10:48～17:11:10。等待不计入性能样本。

**冻结并集。** 原案四组加实际触及的 ace-lowering。按 §6、指南及 1449 的 Spark 平台约束处理。全部在 465368472a 及同一兄弟依赖，制备采用 `python3 -B scripts/fixed-tests.py <组> --prepare-only --debug-tools --out <目录>`。清单与进程收据逐项核对。

1. 五组直接 `cargo t` 报 PREPARATION_REQUIRED（rc=2，0.072 s）。五组制备 rc=2，149.438 s，`scripts/test-governance/toolchains.json` 要求 Windows 的 `ace_trace_runtime.lib`，Spark 产出 `libace_trace_runtime.a`。ace-native 固定组未运行，不计为通过。Linux 等价测试、原生对象与异步集成结果逐项列于上文。没有伪造 .lib 或修改固定组。
2. 其余四组制备 3.321 s 通过。首跑 rc=1，整 205.091 s，driver 204.229 s，Gen1 53、Bridge 12、lowering 12 通过。前端执行 156，其中 6 个 m4::consumer_replay 因 `generated-replay` 缺件报 ENOENT。没有变更代码、测试或选择。按 1467 复建 `cargo build --offline --locked -p ace-aac-syntax-conformance --example m4-generated-replay`（29.739 s）。以 `target/debug/examples/m4-generated-replay prepare-<kind> <profile> "$P/generated-replay/<kind>-<profile>"` 依次制备 generated（scalar、auto）、native-generated（scalar、auto、age-h0、age-component）、native-handwritten（scalar、auto），八份分开核身份。
3. 八包累计 123.041 s，身份前缀逐项同 1467。使用新制备的 release 目录及对应模式，`cargo t ace-aac-gen1 ace-aac-bridge ace-aac-frontend ace-lowering --run-prepared "$P/prepared-four/prepared.json" --out "$P/validated-retry"` 通过。整命令 39.983 s，driver 39.179 s。四组依次列出 66/12/159/12，执行 53/12/156/12 全通过，条件排除 13/0/3/0，未跑均 0。各组调用 5.576/1.270/31.799/0.481 s，nextest 运行 1.343/0.230/30.733/0.081 s。调用含发现、运行与清理，未独立切分的部分不另加。六个首败均实际转绿，子项核验有效，`gate_passed=true`，准备与运行源状态同 3858d8d676f0e692d01670513cdf2f9c12dccc3c00659463461af18d90db03b1。历史告警归属见独立复审。

**prepared / landed / canonical_verified** · 全组 lstat、find -P、干净专树、依赖与占用核查通过。主检出从 a8107d441b 以 `git merge --ff-only plan-1481-dev` 到 465368472a01633b1541c97e4354b193a840e78b。主检出的 http.rs、time_shims.rs 原修改未动（合前后 diff SHA256 前缀 fbba5f033da9）。核对落地时指南、复审、专项路线 SHA256 前缀分别 7d7f6703697e、c48058300507、c06e2b323fcb。无 Spec 增量。按上次覆盖 f93e55dd4c（1470）核新增归档 1471～1479 和本案，1480 在途，本案未触发整十或里程碑回归。归档与交付见[报告](../../reports/plan-1481.md)。

**archived / cleaned** · `outcome: pass` · 归档 d518150b5e，核计划 6/6、链接和报告。归档时计划、报告、路线 SHA256 前缀 41090b02f869、f3cf7daba55e、48b5a5373b61。原始测量、复审、制备、重放、临时目录和构建输出核至 P 和专树 target，无外部安装或保留件。Spark Linux 按 1459 等价守卫，组与 P 逐目录 lstat、find -P、进程 cwd/exe/fd、分支归属与 clean 检查通过后移除。auto-lang 67,459 件 33,750,060,866 B，auto-down 1,444 件 28,167,692 B，P 628,214 件 26,660,130,284 B。守卫及删除 14.995 s。两仓 worktree 登记、lang-1481 组、plan-1481-dev 与 P 均已核销，.retention/policy.json 已更新，持有 0。批量到期判断见上。next PLAN-1482，1490 可并行。

## 10. 待澄清事项

已核进程树和机器码分段，短命进程与共享页误差见 §7。正式配置选择留给 1483。
