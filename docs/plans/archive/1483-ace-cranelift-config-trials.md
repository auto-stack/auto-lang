---
plan_id: PLAN-1483
status: archived
feature_name: ace-cranelift-config-trials
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-28
plan_revision: 1
priority: P0
depends_on: [PLAN-1482]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary]
current_step: 6
total_steps: 6
---

# [PLAN-1483] Spark Gen1 的 Cranelift 配置对照与开发、批量选型

## 0. 变更摘要

用同一制备器、同源受检 MIR 和相同验证集，分别测试优化级与寄存器分配器。给出短迭代、重复批量验证和峰值内存各自的实测取舍，允许全数否决。

## 1. 目标

回答一次源码编辑后哪种配置最早获得正确结果，以及同一 Gen1 要复用多少批才值得增加制备成本。给 1490 留下真实热点对照，给 1492 留下可重建配置和拒绝理由。保持两个公开模式与现有默认值。

## 2. 架构方案

复用 1481 的计时和 1482 的身份校验。只切换 `debug` 直接 AC 构建 Gen1 的函数对象配置。先以独立预期验证，再交错重复测量。用户程序通过各自原有路径编译运行，记录每条路径实际使用的配置。

## 3. 技术栈

Spark Linux ARM64、Cranelift 0.126.2、regalloc2 0.13.5、LLD、ELF、受检 ABC、AV、Gen1 Worker 和 Bridge。固定 Cargo 构建档、工具版本与资源限制。

## 4. 需求分析与背景调查

[总览](../../specs/overview.md) · [原生路线 §5.2](../../design/strategy/auto-native-backend-evolution.md#ace-native-performance) · [专题 §1、5](../../design/strategy/ace-cranelift-optimization.md) · [顺序](../../design/strategy/v06-ace-performance-roadmap.md#order) · [服务边界](../../specs/auto-ac/aac-service-boundary.md)

- 规划快照 `master@595d7013f1`。仅获规划授权。确认且 1482 合回后在 `auto-lang` 专树执行。先核 1481 计量合同和 1482 实际支持值、正式与实验件兼容性。1490 可读基线和计数，计时窗口独占。中端关闭，1484～1489 的流水线改动不得混入对照。
- [1449 指南 §6](../../guides/gen1-build-modes.md)的历史冷建中位 `debug/release` 为 22.04/68.85 s，五例 Gen1 纯编译 3.7574/0.1193 s，Worker 全链 12.7395/8.7057 s。按这组中位数约 12 批抵消额外制备，涉及两套生成路径。该估算只说明复用次数影响选型。当前候选以同版控制组重测。
- `tests/aac-gen1/tests/spark_gen1.rs::same_source_cross_mode_diff_and_43_limits` 只比较两种公开模式。`gen1-worker.rs::run_chain` 的 Spark 普通路径接单文件，`crates/aac-bridge/src/execution.rs::spark_objects` 另行发射用户标量对象。多模块以 `tests/aac-syntax/src/m4_checked_events.rs::run_events_project` 配合事件验证，分开标记 ABC、AV 与原生 ELF。

## 5. 详细设计

1. 扩展 `tests/aac-gen1/examples/gen1-cycle.rs` 的内部试验表。在观察候选结果前按[同源计量](../../design/strategy/v06-ace-performance-roadmap.md#measure)锁样本、主指标、轮次、顺序、权重、噪声界、体积约束、退化上限、工具与缓存初态。每个源码快照固定同一制备子程序二进制及 CPU 特性、检查、ABI、预算、布局、链接，各配置分别使用新输出目录。`release` 保持 A2R → rustc/LLVM `opt-level=3` 外部参考。

| 序号 | 配置 | 唯一比较与假设 |
|---|---|---|
| A | `none + backtracking` | 与普通默认同源重放，核试验入口本身开销与语义，作为实测对照 |
| B | `speed + backtracking` | 对 A 仅改优化级，量额外制备能否换回更快的 Gen1 |
| C | `none + single_pass` | 对 A 仅改分配器，量机器码生成、峰值、溢出搬移与运行代价 |
| S | `speed_and_size + backtracking` | 仅在预先登记体积约束或 B 超预设体积界时追加，对 B 同条件比较 |

2. 每个源码快照核实际单元集合与受检 MIR 摘要、逐单元 ISA 读回及清单匹配，拒绝混用或隐式降级。A→B、A→C 分开做归因，先跑正确性，正式计时交错安排 A 与候选并调换先后。目标明确拒绝某项须记录原错与无产物证据。身份不明、样本错漏、工具缺失或错误结果均不产生有效排名。
3. 以 `tests/aac-gen1/src/mode_diff.rs::compare_compile_observations` 做同模式配置差分。逐例配独立答案、稳定报告、诊断位置、ABC 字节、AV 值、Worker 真实通道和释放终态。路径、时间等按既有白名单处理。Worker 每轮 `lang_nonce` 可变，分别核本轮对象和 ELF 的来源及结果，不能要求随机包装字节跨轮相同。
4. 按 1481 分列 Cargo、制备、真实函数体编辑至首个结果、固定整批重建与复用、Gen1 纯编译、用户工程编译到可用及产物启动与稳态。成功、预期拒绝和撤销分列。记录进程树峰值、CPU、I/O、命中与实际跳过数、CLIF 构造、机器码、对象、链接、代码段与同等剥符号 ELF 字节。另轮取分配器溢出和搬移观测，若只能从反汇编计栈访问与搬移，标为代理并列限制，不把栈访问全算溢出。
5. 总墙钟直接测。Worker 已含 Gen1 执行，整批只计一次制备。对制备较慢而每批较快者，用 `ceil(额外制备耗时 / 每批全链节省)` 估算持平批数，再用冻结长批复核。有命中时另算，分母非正或处于噪声内不报回收期。只减少局部耗时、结果波动过大或超出保护上限时保留原配置。
6. 仅在[专项路线](../../design/strategy/v06-ace-performance-roadmap.md#order)和报告交代分场景建议、未采用数据、适用边界、复建与退回 A 的办法。保留 RACE 默认、AACE 显式启用。M6 服务、M7 同配置固定点、M8 工程复建、M8.5 平台与切换各按原约定。

### 规范增量

无。只扩展试验与差分入口，不变更 1482 身份合同、公开模式、默认配置、生成算法或认证规则。若拟改变默认，须另据组合复验和批准范围处理。

## 6. 测试设计

原定验证如下，实测与排除见 §7。按[流程](../../design/strategy/v06-ace-performance-roadmap.md#workflow)和[指南 §2～3](../../guides/gen1-build-modes.md)准备同版本运行库与工具，显式构建 `--bin ace-aac-bridge`，在 `$P` 下并列制备正式 `debug`、`release`。以下 `configs` 为 T-02 拟增套件，包含实验消费路径，公开模式集成另跑。

~~~bash
set -e
cargo build --offline --locked --release -p ace-aac-gen1-conformance --example gen1-cycle
cargo test --offline --locked -p ace-aac-gen1-conformance --lib mode_diff
(ulimit -s 32768 && target/release/examples/gen1-cycle --suite configs --root "$P/configs")
for mode in debug release; do
  export AAC1053_GEN1_DIR="$P/$mode" ACE_GEN1_MODE="$mode"
  cargo test --offline --locked -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 --test spec_param_hir -- --test-threads=1
  cargo test --offline --locked -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend m4::checked_events -- --test-threads=1
done
cargo t ace-native ace-aac-gen1 ace-aac-bridge ace-aac-frontend
~~~

- V-01 / AC-01　对 A、B、C 和触发的 S 核冷建、暖命中与同根切换。对比各自强冷件，用错误预期身份和首个单元配置错配证明筛选有效。记录退回 A 的首次重开与实际执行。
- V-02 / AC-02　`14/257/43/17/42`、`missing_name`（`ERROR bind.unresolved 0 23..35` 且无新 ABC）、运行时 i32 最大值加一 `gen1.trap/mn.trap.add-overflow` 与 42 除以 0 `gen1.trap/mn.trap.div-zero`。核 `257` 的完整通道。复跑 `m4::checked_events` 的 Counter 与 `v03_same_name_different_package_in_handler_and_ordinary` 别名通过、冲突 `BIND|-10|use-path` 和双跨度拒绝。故意移位、换 ABC 字节和改结果，比较器必须逐项报错。
- V-03 / AC-03　重演 1481 的源码修改、拒绝、撤销与批量序列，纳入 `include_str!` 影响的工具重编与工具身份刷新。用独立预期确认新结果。记录实际执行、失败和排除，报告基线与候选绝对值和配对差值、离散范围、P50/P90、最慢退化与持平批数。
- V-04 / AC-03、04　核同源原始记录、选型计算和单一变量，重放最接近门槛或退化最大的一组。冻结固定组覆盖差分、消费与桥，另重放每个纳入结论的实际 Native 试验。若确需改发射器先核定责任与方案，扩大到 `ace-native` 及对应消费者。

## 7. 验收标准

- AC-01 · work　三项必测配置各有实际结果或可复现的后端拒绝。第四项有触发判断。纳入对比者逐单元读回和样本覆盖均为 100%，零身份串用和静默回退。
- AC-02 · work　所有进入计时的配置对独立预期和 A 零语义差额，变异全捕获。错误候选记录首败并排除，复验原配置可用，清理无遗漏。
- AC-03 · work　按[选型参考](../../design/strategy/v06-ace-performance-roadmap.md#gates)先由 1481 波动冻结判据。开发（D）看编辑 P90 或构建峰值下降 ≥15%，另项和冷建回退各 ≤5%。批量（B）看整批中位下降 ≥10%，峰值增幅 ≤5%。须超出噪声且分列重建和复用。仅批量受益不得更改日常默认。可交付有证据的全部否决，缺测不得当作否决。
- AC-04 · review / merge　独立复核取舍、反例和冻结并集。配置、样本、失败、恢复和局限可由报告复建，向 1490、1492 交接，完成归档清理。

### T-01 · 基线启动前预登记（2026-12-26）

依赖 1481 r1 交付 465368472a、1482 r1 交付 3952f81478 均已归档，后者终审补验 72/72。master@dee2e1d339 确认清理，本案专树 59d390944668896abb1daa400b480fab7da1188e，auto-down ec81459e1beb996235032d3f077124276cb858ab。正式 debug 直接 AC 现为 none + backtracking、ac1-、v3，release 仍为 A2R 与 rustc -C opt-level=3。exp1- 只许内部 debug 子进程，必须保留独立的配置、清单、工具、收据和 ELF 预期。中端关闭。1490 只读基线，计量时不并行施压。第一轮重新建立本案 A/A，1481 的实际波动只作先验。

- 基线按 1481 等价分段。controls 一份，batches 1～3 各一份，edits 1～5 分 debug/release 共十份。各目录独立，按原汇总器全量核 160 个正式区间及控制行，原样本全部保留。只在干净专树/独有绝对路径运行。按原工具选项 jobs=12、32 MiB 栈、同一标准库、运行库与链接器，Worker 请求 5000 ms、截止 6000 ms，编译运行时 32 MiB，Worker 运行时 128 MiB、8000000 步。任何超时、错件或覆盖缺口先保留失败，修复后整轮复验。
- 先正确性、后归因。A/B 只改优化级，A/C 只改分配器，不先组合。B 同等去调试符号的 Gen1 ELF 字节严格超过 A 的 105% 才补 S 对 B。统计同一快照各臂有序函数符号、与 ISA 无关的受检 MIR 和实际 ISA 读回。故意错首单元、换 pin、移诊断、换 ABC 与改结果，首个错误定位后不入排名。明确的后端拒绝另列，不静默降级。正式默认与显式 A 的成本和结果分别复核。
- D 每比较臂 10 次成功体编辑（真实 numeric_literal.at）、10 次拒绝、每类各 10 次撤销、10 次工程系列，原件缓存独立克隆。改源前开始，到独立 oracle 核实 43 或 missing_name 结束，重建制备器、准入器、Worker 的时间计入。按交替 AB/BA 或 AC/CA，奇数轮先 A，偶数轮后 A。主判成功延迟 P90 或进程树 RSS 峰值中位下降 ≥15%，另一项与冷建中位各退 ≤5%，拒绝及撤销另报。RSS 必须核内核高水位及进程重叠。
- 批量每臂 6 次独立制备，按对交错。每批 14、257、43、17、42、缺名各一次和八项事件各一次，均等次数，Worker 不叠加纯编译。单批及一份制备连续四批分判，整段用外层墙钟，看重建到最后一次断言的 P50 降 ≥10%，RSS 峰值中位增 ≤5%。暖批及纯编译另列。持平批数只在分母为正且超噪声时向上取整。不同场景不加权抵消。
- 按专项路线 §4 取各指标 A/A 相对差绝对值与两侧相对中位绝对偏差的最大值。P90 取升序第 N−floor(N/10) 项。门槛与噪声同时满足才可推荐，保护上限独立保留。靠近门槛或最差项按相同完整配对重放，仍不可分辨则保留 A。只建议分场景用法，不改默认、认证和里程碑。

### T-01 · 分段恢复检查点（2026-12-27）

- 59d3909446 的 `--suite baseline --phase controls`、`--phase batches --round 1..3`、`--phase edits --mode debug|release --round N` 分目录。制备 runtime-dev、dev 工具、release 制备器、examples 分别 1.163、33.862、53.243、4.803 s。controls 219.318 s，原输入 86b844fc5727a59e，观察开关同 ELF 4e7e680305d55e2，2373 单元。19:05～19:12 等其他编译。第二批遇 1495 等，剔除 batches2、batches2r、batches2s 及后者两次重放，取第三次完整无冲突重放。三轮各模式六次冷建中位 18.177/67.768 s、首批 49.022/81.179 s、暖批 30.690/13.441 s，尚不判选型。
- 12-27 02:45:49 旧调度退出 0，缺全量汇总，仅有控制、三批、debug 1～4 与 release 1～3 共 11 段通过，release 第四轮及重放 1～9 与 1496/1497 等任务重叠，整段排除。15:10:13 从 release4-replay10 恢复后又见 os-126、os-139 占用。独立目录保留失败，不覆盖或混样。最终只取 `$P/verified-parts` 中的完整段，逐段校验 complete、缺失 failures、占用结果，交 summary.py 全量核对。每个未通过段重新从原始制备开始。
- 当前主线 M7 已交，ef20f55029 已有 M8 草案。主线 Worker 的标量陷阱改为 exit 70 携 scalar_trap.native_reason，工程通道、前端闭包及认证预制也有变化。实验冻结在上述专树版本，按 r1 查原陷阱。合流前重新核实际主线、适配专用观察者并复验，禁止旧版结果与新版合算。

### T-01 · 全量复核与判据冻结（2026-12-28 01:12:40 +0800）

`python3 -B tests/aac-gen1/examples/gen1-cycle/summary.py --self-test` ok，按 verified-parts 顺序传 14 根重算 0.113 s，退出 0，汇总 SHA256 9aeb67d86b83f5420f4f7540149b7bd56040d0ddca5423cedefd0c39bb898f35。241 行去 81 控制，160/160，148 独立、12 内嵌，缺 0。末三段分别 release4-replay14、debug5-replay4、release5-replay19，重叠采样均 0。相应整段排除 14、4、19 次，包含 os、Parser、PACS 和 1508～1516 等并发任务，连同第二批 5 次共排除 42 次，未按快慢删样。复核 HEAD、原始源、工具、CPU 与预算相同，专树 clean。

| 同版普通路径 | debug 秒 P50 / P90 | release 秒 P50 / P90 | debug 时间噪声 % P50 / P90 | debug RSS 中位噪声 % |
|---|---:|---:|---:|---:|
| 冷建 | 18.177 / 21.926 | 67.768 / 70.743 | 20.1136 / 25.7806 | 0.0235 |
| 同根命中 | 0.193 / 0.210 | 0.194 / 0.202 | 4.1066 / 6.8330 | 0.0153 |
| 编辑成功 | 33.241 / 39.461 | 79.235 / 80.983 | 13.6735 / 13.6735 | 0.4057 |
| 拒绝 | 28.895 / 36.690 | 78.396 / 81.143 | 2.5423 / 9.1728 | 0.3734 |
| 成功撤销 | 11.738 / 13.216 | 10.873 / 10.932 | 1.0453 / 1.1174 | 0.3018 |
| 拒绝撤销 | 11.567 / 12.273 | 10.884 / 10.973 | 0.7840 / 6.2608 | 0.0913 |
| 工程 | 13.831 / 13.983 | 1.582 / 1.610 | 0.6133 / 0.4279 | 0.0900 |
| 整批 | 49.022 / 52.658 | 81.179 / 84.190 | 6.8963 / 9.3264 | 0.0235 |
| 暖批 | 30.690 / 30.827 | 13.441 / 13.557 | 0.5230 / 0.5230 | 0.3001 |
| 纯编译含 AV | 5.117 / 5.184 | 0.852 / 0.882 | 0.3803 / 1.0487 | 0.0000 |

成功编辑进程树峰值中位 1626.70/3020.10 MiB，冷建 1595.35/3010.39 MiB。只在 59d3909446 同版产品路径内比较。每个快照实际重编制备子程序，实验 A 为对照。四批用整批与暖批所测噪声较大者（6.8963%、0.3001%），不得把暖批推算当四批实测。其他门槛、顺序与 5% 上限维持预登记，全数否决可接受。主线已过 M8，复验须单列身份与前端差异。

### T-02 · 配置与语义核验（2026-12-28）

专树 cc8d3691c7、d107ca97cb，`cargo test --offline --locked -p ace-native --lib gen1_trace` 2/2、过滤 67、执行 0.09 s 含构建 35.877 s，`-p ace-aac-gen1-conformance --lib mode_diff` 5/5、过滤 24、执行 <0.01 s 含构建 17.547 s。release 例程与 dev Worker 制备 13.152/5.922 s，rustfmt --check、diff --check 和 summary.py --self-test 通过。旧树 core/AV/native 等已有警告，未触及相应位置。三例程及 Worker 只扩展实验观察，不改变生产生成策略。每次改源与撤销在原制备、观察与 Worker 之外也重编实验制备器和事件例程，按原版、实改版核工具、MIR 和 ELF。

`target/release/examples/gen1-cycle --suite configs --phase controls --root "$P/control1"` 243.752 s 首败 1，B 的 verifier 具有两个实际父级，旧校验器只认 compile。按 Cranelift 0.126.2 context.rs 的 optimize/egraph_pass 修复，none 每函数 4 次验证，两个优化级每函数 5 次（另核 Egraph 与 Loop analysis）。A/B 原始明细分别重放 account.py 0.052/0.039 s，删除 verifier 一次与缺 regalloc 均拒绝。audit 及篡改首函数 MIR 摘要拒绝 1.660/1.643 s。以 control2 全量重跑 637.011 s 退出 0，21 行，controls.json SHA256 964c3d91428ff85563ca35e1b689a237b0390c600a492022f75a62a376425cf5。

- 两快照 × 三臂，各 2373/2373 ISA 与有序符号核对，受检 MIR 独立摘要同为 93606f32acc8 / 72b70610c03e。普通与 A 同 ELF 4e7e680305d5，B 348892aa4646，C d07b15d05301。去调试符号字节 12071992、11970136、16622808。B 未超过 A 的 105%，不触发 S。冷、暖、独立强冷及两次退回 A 的命中、准入、执行均通过。错 PIN 双向均在 Worker 编译前、事件与编译准入拒绝，恢复可用。B/C 首单元 d_main 在 index=0 明确报 opt_level / regalloc_algorithm 不符，无发布，完整制备负控 14.043/14.028 s，单独计入制备。
- 6 × 8 真实 Worker、原始报告/ABC、AV、257 完整通道、准确缺名无 ABC、除零与加法溢出、终态及 6 × 8 事件工程通过。位置、ABC、执行结果和通道变异 24/24 捕获。48 个 snapshot 与 6 次 compare 整命令 0.067～3.227 s。测量外逐轮核真实 nonce、对象、链接和 ELF 绑定。
- 原版详细轮 A/B/C 的 CLIF 构造 118.6/115.5/109.3 ms，机器码 2194.0/3306.8/1293.2，内含分配 1004.7/1568.0/160.7，对象发射 16.3/16.0/13.4，链接 268.4/293.4/304.8，另计 MIR 摘要 50.7/53.1/46.8。函数对象 19429176/19329272/23979744 字节。函数区间反汇编 SP 或 X29 读 52909/87102/815256，写 18763/28855/317891，寄存器 MOV、FMOV 130586/143280/75838。属静态代理，含栈帧、局部与 ABI，间接寻址及其他搬移会漏计，不能等同动态溢出。完整选型交 T-03。

### T-03 · 同源配对结果（2026-12-28 01:36:27～05:11:16 +0800）

d107ca97cb4a6ac8ba9057f0ff8d468e84c93146。在控制根 control2 之后，以 `target/release/examples/gen1-cycle --suite configs --root "$P/pair-$pair-$phase-$n" --control "$P/control2" --pair "$pair" --phase "$phase" --round "$n"` 按 AB、AC 各 batches 1～6、edits 1～10 串行，偶数轮颠倒次序。36 段命令 exit 0，AC edits 5 第一次、6 前三次和同机 1518 等重叠（13/8/6/7 个采样），排除整段，各取首次完整无占用重放。有效 32/32，各臂 6 份独立制备与 10 次真实成功、拒绝、各自撤销和工程，所有结果准入通过。按输入、键、工具、ISA、编辑指纹、进程终态、顺序和相邻计时边界重算 0.371 s，汇总 SHA256 dd7c5f9fe917228ba8f1075bddb94ba947e3a8510c41a501a7c6bbded4926fa9。表中秒，A 单独配对，括号为同轮候选减 A 的中位。

| P50，编辑另列 P90 | A → B | A → C |
|---|---:|---:|
| 冷建 | 17.316 → 18.413（+0.769） | 17.157 → 16.453（−0.726） |
| 五例含制备 | 32.332 → 33.477 | 32.098 → 32.047 |
| 首批 | 47.996 → 49.078（+0.761） | 47.692 → 47.880（+0.016） |
| 连续四批 | 139.806 → 140.882（+0.825） | 139.438 → 141.947（+2.391） |
| 暖批 | 30.536 → 30.529（+0.017） | 30.522 → 31.385（+0.874） |
| 纯编译批含 AV | 5.078 → 5.095（+0.027） | 5.076 → 5.151（+0.068） |
| 成功 P50 / P90 | 29.530 / 31.340 → 31.058 / 35.281 | 29.372 / 33.070 → 29.446 / 34.008 |
| 拒绝 P50 / P90 | 29.514 / 34.101 → 30.667 / 34.895 | 30.624 / 34.147 → 29.658 / 33.678 |
| 成功撤销 P50 / P90 | 12.508 / 12.584 → 12.330 / 12.387 | 12.445 / 12.500 → 12.467 / 12.579 |
| 拒绝撤销 P50 / P90 | 12.244 / 12.388 → 12.241 / 12.324 | 12.206 / 13.947 → 12.440 / 12.667 |
| 工程系列 | 13.848 → 13.891 | 13.832 → 13.940 |

成功编辑配对差范围 AB −3.609～+7.107 s（中位 +1.448），AC −12.121～+9.685 s（−0.154）。树峰值中位 MiB 2015.98 → 2037.91、2019.32 → 2012.23，内核单进程高水位约 1595，Cargo 阶段最多同时 17 进程。整批各臂树峰值中位约 1595 MiB，最多 3 进程，不按单次共享页重计推断节省。四臂每臂 82 次请求含 6 强冷，可查 76 命中 46，跳过 138 阶段。暖批 B 节省落在噪声内，C 负节省，冷建与命中均不报回收批数。开发和两档批量均未过门。T-04 整对重放 AB 编辑 8、AC 编辑 5（成功最差 +24.39/+33.02%），AB/AC 批量 4（四批树峰值最差 +51.75/+50.91%），AC 批量 3（四批墙钟最差 +2.34%）。保留原分母。

### T-04 · 重放与交接（2026-12-28，work）

定量数据仍取 d107ca97cb。按 T-03 原命令与控制根，仅换新根，05:12:36～05:45:03 额外 6 个整对（5 个有效，AB 批量 4 首次因 7 次采样占用排除）。A/候选墙钟秒，AB 编辑 8 为 32.55/30.21，AC 编辑 5 为 29.82/28.79，原最慢差均反向。AB 批量 4 四批 144.51/141.84，AC 批量 3、4 分别 145.30/143.54、139.32/141.84。AB 第四轮 B 的树峰值再现 2419.90 MiB，内核最大进程仅 1595.31 MiB，最多 3 进程。AC 第四轮 A/C 均约 1595，未复现离群峰。保持初始全量分母，D、B 全部否决。没有可证明的回收期。T-02 两组错件后的回 A 都已用普通语义执行，实验根与正式根不混用。

- bf7a6e17ec93920e388a50542f3f81e5cf484d54 只新增离线汇总器。`python3 -B tests/aac-gen1/examples/gen1-cycle/config_summary.py "$P/self.json" "$P/control2" "${parts[@]}"`（按 32 个有效根顺序）0.382 s，输出 SHA256 ed95960177d09ad5805be183a709146d68b329efcaa75cdeafef43edc041df0a。与原探针 2 × (256 + 350) 个统计逐项一致，百分比改按差值先除以基准，规避阈值相减误差。--self-test 0.063 s，重复根和缺段分别 0.271/0.388 s 非零拒绝。按实际 commit、无 failures、步骤、预期、内核及顺序重算，未将嵌套时长相加。
- 每个成功编辑 Cargo 预制工具组与 dev Worker 中位分别约 4.8、4.0 s，AB CPU 用户/系统中位 43.65/5.36 → 45.05/5.49 s，输出块 1076176 → 1075360。四批用户/系统中位 AB 131.46/6.71 → 132.61/6.65，AC 131.15/6.64 → 133.17/7.32，输入中位 0 块，输出 305504 → 304688、305504 → 340688。AB 事件工程冷编译 1.669/1.672 s，AC 1.662/1.683 s。独立直接 AC 工程 entry 编译约 77 ms，启动到退出约 2.2 ms，文本集合 128 约 29 ms。43 的单次诊断 A/B/C 准入 1569/1577/1647 ms、Gen1 编译 733/733/735、Bridge 31/31/31、链接 58/61/63、运行 4.51/5.27/6.40，ABC/对象/ELF 均 210/6888/3800 B。后两条均不代表更改了用户后端。
- 按指南 §2 重建 runtime-dev 0.141、dev 4.469、release 1.126 s；普通 debug/release 强冷 17.636/68.068 s。按 §6 两模式分别跑 spark_gen1、spec_param_hir，均 5+4 全过，执行 47.37+16.17/38.33+4.46 s、整 69.399/42.947 s。m4::checked_events 各 12 过，另各过滤 147，执行 31.16/1.04、整 73.189/1.259 s。制备/发现与清理差额含在整命令。共 42 项，0 失败。原 1482 `--suite identity` 重放 186.897 s，14 控制行，14 错载荷拒绝、14 事件准入控制、同键竞争一冷一热。专树 clean，rustfmt、diff 检查过，变更文件无新警告。
- 当前主线 d232a2dfe6 已进入 M8.5，路线 d2b6d3074b 保留原树 r1 结题，后续原生工程归 1520。当前结论仅限 59d3909446 产品输入。无公开契约或 Spec 增量。交独立原树终审。合流时必须复核 M8 已变更的前端、Worker 与认证。实质适配再交独立复审，冻结并集 ace-native、ace-aac-gen1、ace-aac-bridge、ace-aac-frontend 及必要集成由 merge 执行。锁版依赖树同组 auto-parser@58dfaa8437e86ce0dab69cc2ab81883684975d03 detached。





### T-04 · 2026-12-28 M8 合流复验

同组 auto-down ec81459e1b、auto-parser 58dfaa8437，三树无链接且干净。rebase 到 74f234bb3f 后 range-diff 除首提交 cc8d3691c7 → 42a25be2a4 解 Worker 冲突外五提交等价（d107ca97cb → bbc8fcca2e、bf7a6e17ec → 5d9ffecbb4、d390b298cc → 932cdc4c7e、21d03e6536 → c4f48174f3、c7361af8cd → 6ad65931b6）。保留 M8 的 GenNext 准入与原始解码，仅显式模式经 exp1 准入且有本轮探针时保留快照。3fd5cee243 对齐编译器指纹、生成前端锁和 5 个输入文件，核生产者、消费收据与清单。V-02 在此基面按 M8 现行 oracle 验 exit 70、可观察通道 70、准确 scalar_trap.native_reason、空输出和带 nonce 的原始传输。旧 failure 响应拒收。仍核 AV 与完整 257，不改预算。

- 专树 ARM64 runtime-dev、调试工具、release 制备器与例程分别 0.763、14.834、39.448 s。§6 普通强冷 debug/release 各一次命令 33.638/63.322 s，指纹 453857c7c40d，两者均 generated-auto-av、手写 0。spark_gen1 + spec_param_hir 的构建、运行、整命令分别为 debug 17.57、52.24+12.29、82.152 s，release 0.14、47.16+5.26、52.592 s。各 5+4 通过。m4::checked_events 各 12 通过、146 过滤，debug 16.93、17.12、34.110 s，release 0.17、0.53、0.749 s。共 42 通过，发现和清理在整命令内。后续观测变更另核。
- 首次 configs --phase controls（control3）109.809 s 失败，nm 在单元 397 发现发射序与 ELF 序不一致。逐项核 3828 个函数对象，LLD --gc-sections 后 3825 个进入 ELF。5432d9b49c 在原有详细观测内核每个实际输入摘要、定义和大小，从包装及支持对象重定位建根，核 ac8 引用闭包，独立要求所有留存定义按原序与 ELF 地址、大小及反汇编一一对应。仅 ctx_is_domain、其 _0_16 与 _16_32 不可达。全序 MIR、ISA、发射大小仍计 3828，栈访问与搬移只计 3825。未改链接、生成与缓存。
- 重建 13.012 s。cargo test --offline --locked 的 -p ace-native --lib gen1_trace::tests 与 -p ace-aac-gen1-conformance --lib mode_diff 分别 2/2、5/5，过滤 67、41，构建 8.90、5.69 s，运行 0.07、<0.01 s，整命令 9.022、5.733 s。原组对照加 ELF 复核重算 0.796 s，AB 和 AC 各 256/350 项度量与详细结果未变。重复、缺段负控拒绝，配置自检含两个环与未知目标 0.041 s。
- 全新 control4 用时 790.715 s，21 行完成，controls.json SHA256 7a077abbd13f20c027bf2b0e5b65b1c81d457f4802ef9592591879697ba49cc2。A/B/C 原始与改后分别同序 MIR 8480986377cb、a2625e300507，均 3828/3828 ISA。原始剥符号 ELF 为 13997240、13706520、19509240 B。48 例快照及 6 次比较每次 0.341～3.274 s，首单元错配、错件、切回 A、事件均符合。独立读取 0.382 s。compare 副本 1 正 8 负 2.705 s，错原因、漏证据、旧响应、截短通道、错退出码、换 nonce 传输、换执行件摘要、成功伪报 trap 均拒绝。以上为合流验证，与 59d3909446 的正式配对分列，未据此另作排名。


### T-06 · M7-C1 前置实跑（2026-12-28）

Spark ARM64，专树 5432d9b49c（后继 54b7c11631 仅复审文档）。锁 auto-parser@58dfaa8437，设 AUTO_PARSER_DIR 为同组解析器，AUTO_PLAN_ARTIFACTS=$P、M7_C1_DIR=$P/m7-c1。清除外部制备、实验、模式、复用与切片变量，空根执行 `cargo run --offline --locked -p ace-aac-gen1-conformance --example prepare_m7_c1_three_gen -- --out "$M7_C1_DIR"`。工具 dev 构建 3.14 s，运行库 1.65 s，release 工具 3.76 s，Gen1 91.77 s。并行生成 Gen2 编译器、Boot 278.55/290.19 s，Gen3 1443.03/1492.93 s。12 次搬移探针通过。独立 cmp 两代编译器、Boot 及两份 ABC 均 0 字节差，依次为 13710680、1024632、7128066、388928 B，SHA256 前缀 f8b9a502114b、9606ea631b9e、1c73d6d13d08、07013a775c36。

整命令 1887.307 s、rc=1。制备器预建 generator/gen1，gen-next --build-generator 在 0.12 s 拒绝独占创建，gen-next.output / File exists (os error 17)。单独以空子目录复现 rc=1、0.130 s，无写入。与 master 的制备器、gen-next、四例源码逐文件一致，未修改认证或补写收据。三代生成器、全量 CL、AMP/1338 及后续父门未完成，无 m7-c1-receipt.json。见 D-1483-01 和 PLAN-1525 r1 草案 e722d97299。四项日常认证未运行，固定组不可签收。

### T-06 · 冻结组及可独立验证范围（2026-12-28）

以 54b7c11631（审定 5432d9b49c，后继仅补审文档）为冻结候选。构建和执行前检查全机占用，无竞争任务。下述时间均为秒，Cargo 发现、清理在整命令内，未独立计时。

| 范围 | 执行结果 | 制备或重建 | 运行 | 整命令 |
|---|---|---:|---:|---:|
| §6 运行库、调试工具、release 例程 | 全部成功 | 0.143 / 4.239 / 1.076 | — | 5.458 |
| 正式 debug、release 强冷 | 指纹、生成前端、编译器摘要各与补审前一致 | 36.381 / 66.642 | — | 103.023 |
| debug Spark+HIR、事件 | 5+4、12 通过，事件过滤 146 | 4.66 / 4.87 | 52.05+12.25 / 17.00 | 69.021 / 21.932 |
| release 同上 | 5+4、12 通过，事件过滤 146 | 0.12 / 0.17 | 46.77+5.10 / 0.60 | 52.033 / 0.808 |
| Native ARM64、另重放 runtime | 77 通过、21 忽略、10 过滤，另 3 通过、9 过滤 | 0.12 / 0.11 | 1.84 / 0.49 | 1.911 / 0.645 |
| Gen1 lib、bins、certification、gen1 | 74 通过、13 忽略，三代四项未运行 | 0.10 | 12.16 | 12.343 |
| m4-generated-replay 八包 | 8/8 制备成功 | 26.987 + 113.075 | — | 140.062 |
| ace-aac-bridge | 12/12 通过 | 两组合计 1.762 | 0.190 | 1.080 |
| ace-aac-frontend | 155/155 通过，3 条件排除 | 同上 | 189.290 | 190.100 |

- cargo t --list、四组 --select-only 分别 0.290、0.084。四次 nextest 调用，scripts/fixed-tests.py ace-native ace-aac-gen1 ace-aac-bridge ace-aac-frontend --prepare-only --debug-tools 制备 121.833、rc=2。trace-runtime-build.log 显示已编译，Linux 生成 target/runtime-dev/libace_trace_runtime.a，toolchains.json 仍要 ace_trace_runtime.lib，报 prepared tool artifact missing。无伪造或豁免。另三组工具制备成功 2.907，三代收据缺失，未启动三组联合执行。
- 按 1449、1482 的 Spark 路径，`cargo test --offline --locked -p ace-native --lib --test spark_async_port_1479 --test spark_elf_1391 --test spark_object_1390 --test spark_runtime_1404 -- --test-threads=1 --skip audit1027_utf_02`，再对 spark_runtime_1404 加 `--ignored project_entry collection_ownership collection_error_cleanup --test-threads=1`。Gen1 按 1508 的 `cargo test --offline --locked -p ace-aac-gen1-conformance --lib --bins --test certification --test gen1 -- --test-threads=1` 验可执行目标。
- 公开 release、M4_GENERATED_REPLAY_ROOT=$P/generated-replay，显式准备 generated 与 native-handwritten 的 scalar、auto，以及 native-generated 的 scalar、auto、age-h0、age-component。独立制备两组并执行 `cargo t ace-aac-bridge ace-aac-frontend --run-prepared "$P/prepared-two/prepared.json" --out "$P/validated-two"`，整 191.488，driver 191.219，两组执行与制备来源 e5a3635f78c2 一致，child_validation 均有效，not_run=0。前端按原条件排除 v03_handwritten_delimiter_records_native、v01_handwritten_control_native_parity_two_file、v03_generated_project_native_prepared_driver。以上保留真实分母，互相有覆盖，不合算成四组通过数。




## 8. 执行步骤

确认且 1482 合回后从已验 `master` 建 `$HOME/autostack/.wt/lang-1483/auto-lang`（`plan-1483-dev`），登记 `P=$HOME/autostack/plan-artifacts/plan-1483`。主检出只作簿记，按任务号同步可用跟踪器。

- [✅] T-01 work · 接 1482，复跑 `(ulimit -s 32768 && target/release/examples/gen1-cycle --suite baseline --root "$P/cycle")` 对照，在 §7 登记 §5 的试验表、样本与判据，V-01、AC-01/03。
- [✅] T-02 work · 接 T-01，扩充 `tests/aac-gen1/examples/gen1-cycle.rs` 和 `src/mode_diff.rs` 复用入口，跑身份、独立预期与变异，V-01/02、AC-01/02。
- [✅] T-03 work · 接 T-02，按 §6 的 `configs` 顺序先比较 A/B 再 A/C，按条件补 S，核首个结果、整批与资源，V-03、AC-03。
- [✅] T-04 work · 接 T-03，重放最差项和退回 A，按 §6 回归，记录分场景结论与未获益项，提交专树，V-01～04、AC-01～03。
- [✅] T-05 review · 接 T-04，同树独立重算收益并重放错件、语义变异和代表性对照，核遗漏、告警及 AC-01～04，写 `docs/reviews/plan-1483.md`。
- [✅] T-06 merge · 独立通过后冻结 §6 并集，核批次到期，合回 `master`，写 `docs/reports/plan-1483.md` 与路线，归档、按守卫清理及对账，AC-04。

## 9. 复审记录

`stage: new` · `PLAN-1483 r1` · `outcome: pass`（草案已备）· `next: work`（待确认及 1482 合回）。未实施、未实测、未复审。确认时登记批准快照。后续分别记首败、重放、阶段耗时、覆盖、排除与债务。

用户已确认 00e2119348 r1 批次。1481 与 1482 交付后在 Spark 进入 T-01。基面、窗口与依赖实核见 §7。

stage: work · PLAN-1483 r1 · execution_done · reviewed candidate bf7a6e17ec · next: review。完整实测与选型见 §7。

stage: review · final · PLAN-1483 r1 · bf7a6e17ec · 独立复审 d390b298cc 结论 needs_fix。F-01 影响 AC-01～03 的离线校验。错 ABC 摘要、截短 PIN、首 ISA 符号换名与 A/A 缺 commit 未阻止排名。原始证据独立重算 416 行、2312 步、328 收据及有效样本，数据本身有效。T-04 重开，限修复离线读取并复验，next: work。详见 [复审](../../reviews/plan-1483.md)。

stage: work · F-01 修复 21d03e6536 · T-04 execution_done。只修改离线读者，原生产者、输入与全部运行样本未改。核 A/A schema、40 位 commit 与覆盖。对照控制轮详细 MIR 与有序 ISA、同例 ABC、prepare.stdout 全 PIN、磁盘收据、子命令计量与消费者真实输出。固定 JSON 键序。config_summary.py --check-evidence 自检 0.099 s，--self-test 0.041 s。原全部 32 段 1.498 s、复验 0.745 s，2 × 606 项左右值与配对差、命中和判定均与修复前相同（新规范化 SHA256 47d6274dcdc6e16b4c7d80248e9f99e9c8b448dbc8f5176abfe2f8fd600799c0）。重复、缺段、反序各 0.419/0.716/0.474 s 拒绝。以首正式段独立副本从 CLI 原样重放，正控 0.714 s，改结果/摘要/PIN/符号/删 commit/命中轮错 PIN/复用轮错 ABC 各 0.125/0.146/0.121/0.134/0.090/0.132/0.134 s，均 rc1 且无排名，含造样清理整 1.648 s。next: review。

stage: review · final pass · PLAN-1483 r1，原树审定 21d03e653690c64898cea4b38818340aef651e1b，独立复审 c7361af8cd5863b060ad014b23222b8819065904。F-01 关闭，CLI 副本 2 正 18 负均符合，含准备清理 4.199 s。全量重算 0.742 s 与修复数据逐字节一致，缺段、重复、乱序均拒绝。无 Spec 增量。next: merge。主线 M8 的实质变动将按工作、补审及冻结并集另行验证。

stage: merge · PLAN-1483 r1 原专树 c7361af8cd → master@74f234bb3f。组内三仓 clean、无链接，rebase 首提交在 gen1-worker.rs 与 M8 冲突。保留主线认证与 trap 解码，补做新前端身份、实件、反例、独立复审和冻结并集，原 59d3909446 测量不与新树拼样。next: work。

stage: work · PLAN-1483 r1 · M8 补验 5432d9b49cb4f0e86fd5ffa788e768769c7ee82f · execution_done。原排名不变，§7 记录合流前后实件。固定并集含 M7 三代认证新前置，制备核查中。next: review。

stage: review · final pass · M8 合流审定 5432d9b49cb4f0e86fd5ffa788e768769c7ee82f，复审提交 54b7c11631442322802649a5aabaee7f84419845。重算旧汇总不变。独立核 6 张图各 1 根 14308 边、10/10 图反例通过（整段 2.116044 s），48 份快照含 42 个不同 nonce，compare 3 正 21 负符合（7.310691 s）。无 Spec 增量。next: merge，仍需冻结组。

stage: merge · PLAN-1483 r1 · outcome: blocked · 2026-12-28 · reviewed_commit 5432d9b49cb4f0e86fd5ffa788e768769c7ee82f · candidate 54b7c11631442322802649a5aabaee7f84419845。未达到 prepared。D-1483-01 阻断 ace-aac-gen1 四项三代认证的显式制备，不能将分项绿计作冻结并集绿。见 §7 和 PLAN-1525 草案。

为隔离错误，保留失败目录，在 $P/m7-producer-check 下按 1508 用新子路径运行三次 `target/release/gen-next --target linux-arm64 --build-generator "$parent" "$AUTO_PARSER_DIR" "$root/$gen" 1200`。Gen1/2/3 各 rc=0，11.650/59.715/59.529 s。三份实件均为直接 AAC、无 Rust/A2R/ace-core 回落，各核父编译器 SHA256，生成器 ELF 2437048 B、SHA256 2bf101e231e82a304c21d621c8ca4a04ad1b44280a0134ab3669d29bb65a4402，cmp 全同。收据 m8.a2.generator-direct-aac-build/1 均仅写 elf_sha256，缺制备器查找的 binary_sha256。未改写或转填认证收据。

next: 1525 获确认并按独立流程修复合入后，在本案原专树同步、重制并复核受影响组与审定差异，完成 T-06 后再交 1490 T-04。主树未接入候选代码，未归档或删除专树。1483 组内三树 clean、无链接，两个在途材料目录均登记为 active。批次核对 c8dcf43a21 及 92199e41b1 的 1516/M8 实际收据，之后交付 1517～1519、1523、1524，M8.5 未联合签收。1483 本次未交付，未推进批次水位。

stage: merge → review · 1525 已交付 ad4690bd75 并归档清理 c78655dfe4，解除 D-1483-01。沿用 1483 原树，复核三树后重放到最新 master，既有候选 54b7c11631 相对 74f234bb3f。新基面除文档外仅 1525 的制备器、日测及 Native 测试适配。依原预算在本案独立全新 renew/m7-c1 及空缓存重制，不复用 1525 材料。提交后仅针对受影响部分补充独立复审，原实验选型及未受影响输入保留。

stage: review · final pass · 1525 后续合流独立补审。原 9 条提交重放到 17e3e6aeca，全等。reviewed_commit 66f7960cfc13e0d1a3a6d436ba4dbf407de7a40e，纯文档 5bee6e3209。等待 os-122 181 s 后，M7_C1_DIR=$P/renew/m7-c1 新根及新缓存独立制备，整 2823.159 s，Gen1 release 未命中 97.68 s，Gen2 277.87/287.54 s、Gen3 1441.01/1494.80 s。三份生成器 11.63/60.20/60.02 s，CL 各执行 752、复用 0，用时 255.38/349.52/349.52 s。740 项原始清单及三代逐行核对一致，顶层 SHA256 d25862b17ca5276a6b58ee38313fbd59dcfc6aa903b2b69f8ba2747df2ef4d0f。独立父门探针 rc=0、0.923666 s，真实 646/752 rc=3、0.788335 s，日测 V01～04 各 1.55/3.33/1.60/8.68 s。原 14 段基线和 32 段配对重算无漂移。control4 的 19 个旧路径中 target/release/prepare-gen1 和 target/debug/abc-av-run 后续重建，当前摘要分别 e6147a645304、586f8e8e8a8b，保留按原身份复核的旧证据，未混作当轮实件。无规范增量，AC-04 冻结并集归 merge。

stage: merge · prepared / landed / canonical_verified · AC-04。审定后仅主检出簿记 a5f988456a，10 条重放提交 range-diff 和最终文件全等，合流复审 5bee6e3209 对应 ee3b58bfab2160cc71cd8416803b041c3a5d55b1。13:31:08 master --ff-only 合入，未改用户 time_shims.rs。无规范增量。[终审 §8](../../reviews/plan-1483.md) · [交付报告](../../reports/plan-1483.md)。

- 冻结时使用本专树 $P/renew/m7-c1、$P/m8-final 的已验同版公开制备件与 $P/generated-replay 八件。cargo t --list / --select-only 0.102/0.078 s，四组 --prepare-only --debug-tools 66.546 s，原 Windows trace 库路径缺件 rc=2，已核 libace_trace_runtime.a 和固定清单，未计通过。
- 以 scripts/fixed-tests.py 单独制备 ace-aac-gen1 ace-aac-bridge ace-aac-frontend 后 cargo t 三组 --run-prepared "$P/renew/prepared-three/prepared.json" --out "$P/renew/validated"。整命令 2.895/46.812 s，制备/驱动 2.766/46.391 s，source_state 0d2211ee5a26fadb…，child_validation 皆有效。依次 78、12、155 选中且全过，13、0、3 排除，not_run=0。含发现清理的各组 15.482/1.112/29.759 s，四项三代日测均过。
- Native 按上列 1449 等价命令复验，77 过、28 忽略、10 过滤（1.958 s），显式 runtime 3 过、9 过滤（0.661 s），--lib spark_1338 -- --ignored --test-threads=1 --nocapture 实跑 7/7、69 过滤（16.143 s），142 次请求。Windows 和其他平台排除未计入。
- 冻结配置 A 保留，B 和 C 未达门槛，S 无触发。1483 的测量不能代替 M8 的 1520，1490 独立核候选。临时命令、探针、测量、实验缓存、复制件、复审和重制输出均在专树及已登记 P，均无链接或进程持有，未发现外置消费或安装遗留。待清理回执。

stage: merge · archived / cleaned · outcome: pass。归档 ff2dba2736，计划/复审/报告 SHA256 前缀 7a42ec8609a7、3d1aa39c469e、8cca5bda6120，21 链接均有效。Spark find -P、lstat、分支、进程及路径核验后移除 ~/autostack/.wt/lang-1483/{auto-lang,auto-down,auto-parser}、空组及 plan-1483-dev（73,183 文件、38,425,422,313 字节）。删除 P=~/autostack/plan-artifacts/plan-1483 共 3,621,158 文件、189,373,028,324 字节，更新 policy.json，无遗留或持有。上次 c8dcf43a21 后含 1517～1519、1523～1525 与本案，无整十或新里程碑，全量未到期。

## 10. 待澄清事项

T-01 由计量负责人用 1481 实测确定噪声界、样本和体积触发条件，先登记再看候选。若平台无法支持某种配置，T-02 交原始拒绝和适用范围，保留其他有效对照。若需要改变公开合同、预算或验收范围，先提交修订供确认。
