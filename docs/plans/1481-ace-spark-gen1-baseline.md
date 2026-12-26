---
plan_id: PLAN-1481
status: executing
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
current_step: 3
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

[专项路线与依赖](../design/strategy/v06-ace-performance-roadmap.md#order) · [测量约定](../design/strategy/v06-ace-performance-roadmap.md#measure) · [Cranelift 专题](../design/strategy/ace-cranelift-optimization.md) · [仓库总览](../specs/overview.md) · [Gen1 交付合同](../specs/auto-ac/aac-service-boundary.md)。代码审计基面 `master@595d7013f1`，仅本仓 Spark Linux ARM64。生产默认 RACE，显式 AACE。M6 同文件改动串行对齐，不改变 M6～M8.5 签收或现有认证。

- [审计表](../design/strategy/v06-ace-performance-roadmap.md#audit)分列 1448 探针、[1449 指南 §6](../guides/gen1-build-modes.md)、1455 和 1467。前置已交。22.04 / 68.85 s 为历史强冷中位。17.226 / 72.333 s 是 M5 候选复建，均不能代替当期结果。
- `tests/aac-gen1/src/lib.rs::prepare_direct_debug` 用 `a2r_emit_ms` 记四段合计。`direct_ac.rs::build_direct_ac` 的 `lower_emit_link` 覆盖子段。`tests/aac-syntax/src/native.rs` 嵌入模块。只计修改后的制备命令会漏算 Cargo、工具重装与首次验证。
- [Design 78 §2.2](../design/78-v06-aace-and-product-architecture.md#m4-gen1)与[后端路线 §5.4](../design/strategy/auto-native-backend-evolution.md#ace-perf-metrics)要求实际路径。`gen1-worker.rs` 在 Spark 明拒工程请求。工程到事件、Worker 单文件到原生结果、直接 AC 工程到 ELF 各报实际覆盖。

## 5. 详细设计

1. **固定输入。** 从专树干净提交生成有序清单，锁工具摘要、CPU/频率策略、并发、运行库、环境、模块闭包、模式、预算、用例、期望和缓存初态。各轮记录实际运行工具与 ELF 摘要、实际 ISA 配置。验证集与计时器编译成本另报。固定的外层计时器只调度。每次启动新构建的制备与准入子进程，核其当前可执行件摘要和内嵌的 `compile_fingerprint()`。不得让修改前启动的驱动代为制备或准入。
2. **真实编辑。** 对 `aac/semantics/numeric_literal.at::radix_digit` 的十进制分支做等价函数体修改，如把 `c - 48` 拆成局部值再赋给 `value`。证明该分支被 `81 - 38` 触发、输入和原始 MIR 已变。若降级后完全相同，先换可观察的等价控制流改写并重新冻结。每轮从已核的相同初态出发，在独立缓存根预热原版，编辑版首次制备必须未命中。分开测撤销命中与已见编辑重放，不能反复 A↔B 只计双命中。每次编辑和撤销均从写入前开始，计受影响制备器、Worker 等重编与重新装配。新进程核源码指纹、实际 ELF 与返回 43 或 `missing_name` 的准确拒绝。另以隔离夹具变更 `semantic_driver.at::diagnostic_name` 的诊断标记验证旧件会被识破，随即恢复原字节。不得将变异件纳入性能样本或提交。
3. **阶段。** 在 `crates/native/src/linux_lang.rs::build_stdlib_ac_linux_inner` 保留 `DirectAcTrace` 原口径。拆装配、check、整模块 lowering、authorize、units_admit（逐定义降级、扫描、可达裁剪、布局、接口）、emit、link、发布与锁等待。记录各层输入、访问、存活、复制字节和次数。`closures_lower.rs::emit_admitted_for` 分列 ISA、ObjectModule、Context、FunctionBuilder、CLIF、define_function、finish、emit 与后续写盘，包装和 shim 另列。
4. **避免误归因。** 锁定版 `cranelift-object` 的 `define_function_with_control_plane` 同时执行 `ctx.compile` 与重定位、入对象。诊断轮用 `cranelift_codegen::timing` 每线程采集 compile、vcode_lower、regalloc、vcode_emit 等嵌套区间，其中 compile 包含验证、优化和 ISA 编译。单报 VCode 降低、分配和编码，显式分离或标明外部的参数应用、重定位、对象定义和未覆盖时间，不能把 compile 全算机器码或把残差全算对象。不重复编译。校核真实采样非空，不能以整个 define_function 代替机器码。恢复原 profiler，另测开关开销。精细计数与主计时分轮。
5. **消费。** 分解 `tests/aac-gen1/src/bin/gen1-worker.rs` 中准入、编译到 ABC、Bridge 对象、链接、执行及父进程判定。保留预算和随机 nonce。按[测量约定](../design/strategy/v06-ace-performance-roadmap.md#measure)报 CPU、整树峰值与采样误差、磁盘、各缓存层、对象和 ELF。对子进程短于采样周期、缺失读数、并行重叠与无法解释的差额单列。不能以父 RSS 冒充进程树峰值。
6. **统计与交付。** 两模式同一输入先强冷、同根命中，再编辑、撤销与重开。主对照固定默认 debug。重复 A/A（两轮使用独立且同初态的缓存）后取各主指标两轮差和组内离散度建立噪声区间，冻结后续 D/B/M 的重复次数、权重、主指标、回退限和无效样本处理。按关键路径可消除时间与可释放驻留量排序交 1482、1483 和 1490。报告写入本案与路线，夹具和命令随仓交付。

### 规范增量

无。仅增加显式观测与验证入口，不修改清单格式、消费准入、公开 flag 或执行语义。复跑说明另入 `docs/guides/gen1-build-modes.md`，更新路线进度。

## 6. 测试设计

以下由 work 在专树执行，全部待跑。按[指南 §2–3](../guides/gen1-build-modes.md)准备 P、绝对 LLD、runtime-dev、优化制备器与同父 `debug/release`。干净树构建工具时显式追加 `--bin ace-aac-bridge`，再剥调试信息。M35_RUNTIME_DIR 指向同一 ARM64 runtime-dev 目录，按样本准备对应文本库。T-02 交付下列新 example，T-03 补全计量。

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

固定组覆盖 native、Worker、Bridge 与事件消费。触及共享降级再加 `ace-lowering` 与实际下游。组和显式 Spark 入口分别核数。按[共同工作流](../design/strategy/v06-ace-performance-roadmap.md#workflow)记录平台排除，不能以零选中或包装退出码判通过。

## 7. 验收标准

- AC-01 · work · V-01/02 全部独立预期一致，误接纳、错误回退、错误发布各 0。两模式都以当前工具通过。故意错件、错值与错位置均能触发拒绝。
- AC-02 · work · V-02/03 两模式每组强冷、命中和批量各 ≥3 个有效样本，成功、拒绝及撤销各 ≥10 个编辑样本，列 P50、P90、范围及失败。至少 1 个真实多模块工程、1 个直接 AC 工程入口，所有覆盖项均能追溯到生产者与终点。全链计时包含必要重编。
- AC-03 · work · V-04 每个实际阶段都有计时或明确跳过原因。串行父区间按互斥子段、残差和舍入误差对账，重复累计为 0。每层缓存分母、在途字节、进程树峰值与限制齐全。交一张噪声与[阈值冻结表](../design/strategy/v06-ace-performance-roadmap.md#gates)，至少两项瓶颈假设有数据支持或被排除。无需首案提速。
- AC-04 · review · 独立按 §6 分辨真实成功与错误对照，漏项、债务、告警和 Spec 影响有结论，未闭阻断为 0。
- AC-05 · merge · 冻结并集、主线落点与归档可追溯，核清证据和目录，未知残留为 0。

### 执行记录

T-01 · Spark NVIDIA_DGX_Spark ARM64，专树 `~/autostack/.wt/lang-1481/auto-lang`、`plan-1481-dev@ce746efe05`，兄弟 auto-down detached ec81459e1b，P 已登记。按指南 §2–3，offline locked、jobs=12、栈 32 MiB，runtime-dev、dev 工具、优化制备器用时 1.411/42.629/65.513 s。剥调试 Worker/Bridge 的 SHA256 前缀 3034d23e1db5/a7ec97f4bda4，制备器 f9906d313dde、集合库 da6dbc04234b、LLD d15019606d78。原件 `--mode debug|release --cold --cache-dir "$P/pre/cache" "$P/pre/$mode"` 收据 23.290/70.340 s，前者 lowering/authorize/units_admit/emit/link 为 2764/2/13800/2734/332 ms，后者 rustc 60818 ms。单次走查不算 A/A。独立 abc-av-run 补核 17、42 的 280/210 B，SHA256 68ba81488cb4/585f4752cf13。沿用 spark_gen1 的 14、257、43、首诊与 trap、6 s Worker 上限、原 capability 与预算。编辑原文先备份到 P，仅匹配预期字节才还原，重编核原指纹。

T-02 · 驱动、工程夹具、独立 AV、Worker 与计量在专树 aaa5c24c9c。首轮手工试制漏建父目录，明确拒绝后建立目录重试。工程 events 8 项 13.004 s，直接 AC 11 项 1.118 s。首次 controls 在 wrong-label 因仅匹配 stderr 误报，实际 stdout JSON 为 `unexpected report "ERROR bind.unresolved.marker 0 23..35"`。6778deb8a3 改核 JSON、错误类别和退出码。重放 controls 248.747 s 通过。十进制 8→7 隔离见证返回 34，真实编辑前后原始 MIR f1cfab805aa0→8bd007c4fc99，指纹 ba2dc3802592→e21da5356d，独立 AV/Worker 得 43，拒绝位置不变。标记变异 af260fb73091，错标签、旧准入器、命中旧制备件、旧 Worker 依次以错误报告、源码指纹两次、Worker 摘要各 rc=1 拒绝。缩权拒绝 platform.file，取消 rc=−9 无输出和缓存条目，隔离一处隐藏暂存，同根重试得到原 ELF f78f17e260c2 与 42。每轮还原后核原指纹。7326781a6b 补故障自动复建、AV 锚点、跨轮身份和指南。

T-03 · V-04 真实关/开原生计量 ELF 相同。计量样本独立，禁止把 `env_scan` 与其父段相加。Python 自测 `meter.py --self-test` 0.233 s（非主线程子进程及取消、截断等负控），`account.py TRACE RECEIPT` 0.040 s（删 regalloc 拒绝），`summary.py --self-test` 0.044 s。最初 10 ms 周期下短身份命令 90/100 次未取到有效 RSS，前 10 ms 加密至每 1 ms 后 100/100 有效。固定组已 `--list`、`--select-only` 核五组。等同机 136 s，7326781a6b 下 `cargo test --offline --locked -p ace-native --lib --no-run` 与 `-p ace-aac-gen1-conformance --example gen1-observe|gen1-project-cycle --no-run` 准备 41.242/19.426/2.778 s，逐例 --exact --test-threads=1 含启动各用 4.81/79.94、1.80/0.90、1.39/1.09/1.02 ms，7/7。主机运行的显式制备、性能活动和日常测例分列。

T-04 · 冻结 7326781a6b，按指南 §8 执行 `--phase batches --round 1..3`（每轮两模式）、`--phase edits --mode debug|release --round 1..5`，`--phase controls` 复核。每轮 A/B 或 B/A 交错，每个场景等权逐项报，五例/全批、成功/拒绝不混合。强冷为整批首段。失败保留并按整轮复验，不以超时或慢值选样。待完整统计、适用集成、复审和冻结并集。

## 8. 执行步骤

用户已确认本批计划，按[工作流](../design/strategy/v06-ace-performance-roadmap.md#workflow)从最新已验 master 建 `~/autostack/.wt/lang-1481/auto-lang`（`plan-1481-dev`），登记 `P=~/autostack/plan-artifacts/plan-1481`。不得在树内创建链接。

- [✅] T-01 · work · 核 1449/1467 后的工具、`tests/aac-gen1/src/{lib,direct_ac}.rs` 和实际消费者。按 §6 复建原件，冻结样本、预算、对照和还原步骤（V-01，AC-01）。
- [✅] T-02 · work · 接 T-01，新增 §2 驱动，复用 `mode_diff.rs`、`spark_gen1.rs` 和工程入口，先跑编辑/撤销、错件与错误预期控制（V-01～03，AC-01/02）。
- [✅] T-03 · work · 接 T-02，在 §5 列出的 native、制备和 Worker 入口补可关闭的计时与资源对账，执行 V-04（AC-03）。
- [ ] T-04 · work · 接 T-03，执行 §6 全部适用命令，回放无详细插桩对照，更新指南与冻结表，提交覆盖、失败和归因明细（AC-01～03）。
- [ ] T-05 · review · T-04 后独立逐条复核 AC-01～03 和 §6 反例、实际消费者、未跑项、告警与规范增量，记录冻结提交和结论。修复退回原树重验（AC-04）。
- [ ] T-06 · merge · T-05 通过后复验冻结并集，核真实子项与批量回归到期，合回 master，更新本案[路线条目](../design/strategy/v06-ace-performance-roadmap.md#order)、报告与适用 Spec，归档并按 guard 和登记清理专树、分支与材料（AC-05）。

## 9. 复审记录

`stage: new` · `PLAN-1481 r1` · `outcome: pass`（草案编制） · `next: work`（用户确认及前置满足后）。未执行、未复审，无性能结论。work 在 §7 追加命令、样本、首败、重试与排除，独立复审在此绑定提交、反例与处置。

### 执行交接

2026-12-26 用户确认 00e2119348 的 PLAN-1481～1492 r1。按 §8 先执行 1481，前置已核，主线 a60400b89f 含 M6 新交付，保留外部调用与既有准入。T-01 开始，性能结论待测。

## 10. 待澄清事项

无待选产品模式。T-01 实核采样权限与短命子进程可见性，若进程树或机器码无法分离，先补量测并标明误差，未取得关键指标不得启动选型。
