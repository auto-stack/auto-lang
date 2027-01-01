# ACE · 自举期间的 Auto 中端优化

2026-12-30 · [Design 85 §2](../85-aace-native-optimization.md#mir) · [Spark 专项顺序](v06-ace-performance-roadmap.md#order) · [Design 43](../43-ac-av-typed-mir-and-abc.md#ace-mir-clif) · [Cranelift 使用优化](ace-cranelift-optimization.md)

**方向已定，实施方案待确认。** 1483、1490 已按 r1 对照 Rust 直接 AC 生成的 Gen1。后续语言级优化只在 AACE 的 Auto 编译器 AAC 中实现。取消从直接 AC 向 AAC 移植规则的旧安排。首轮至多验证一条可独立关闭的局部规则，不引入通用 SSA 或新的机器 IR。

## 1. 哪一层拥有决策

| 层次 | 职责 | 首轮边界 |
|---|---|---|
| Checked HIR | 提供类型、所有权、借用、调用目标、效果及源码位置 | 只使用已核实的事实。A2R、A2C 可单独采用分析结果，保持结构化输入。 |
| AAC 的受检 Typed MIR | 用 Auto 核前提、构造候选、保留来源并重新验证 | 一次改一个函数、一个基本块、一个规则。保持函数签名、控制流出口、外部调用契约和清理责任。 |
| Bridge 与机器后端 | 重验 ABC，核布局和 ABI，生成 CLIF 与对象 | 禁止把 CLIF 类型写入共享 MIR。通用指令选择、寄存器分配继续留在后端。 |
| 其他消费者 | 复用相同输入语义和独立预期 | AV、CTE 仍走原路径。以后逐个核对指令预算、错误位置、可观测事件和资源上限，再决定是否启用。 |

分别追踪两次编译。父代编译 AAC 时，记录改写如何影响下一代的运行。该代编译用户工程时，再从工程源码追踪到实际执行件。编译器自身提速不能证明用户程序也应用了规则。

## 2. 变换边界与失败处理

[1491 r2](../../plans/1491-ace-mir-local-transform.md) 拟在 [AAC 的 `emit_base_mir`](../../../aac/hir/core_hir.at) 内接入，保留现有 ABC 格式。

1. **限定入口。** 仅 [M8 CLI](../../../crates/auto-lang-ace-host/examples/m8-aace-cli.rs) 的显式 AACE 原生 build 与 [gen-next](../../../tests/aac-gen1/src/bin/gen-next.rs) 的原生自举实验传入选择。run 也请求 MIR，普通 MIR 与 CT 都可经 [Auto 驱动](../../../tests/aac-syntax/semantic_driver.at) 的 control 4。两项都不能单独启用规则。check、run/AAV、CT、事件、AA2R 及诊断旁路沿用原路。
2. **保留原始校验。** `lower_base` 后先经 [`verify_base_with_blame`](../../../aac/mir/verify_base.at)，原始错误照常报告。只为前提已证明的命中建立隔离候选，记录函数、块、槽、规则版本与放弃原因。保留预算、截止和取消检查。
3. **重验再发布。** 候选重跑验证，核签名、源码位置、求值顺序、首个失败、异常边与清理。通过后由 [AAC 编码 ABC](../../../aac/mir/base_abc.at)，[Bridge](../../../crates/aac-bridge/src/execution.rs) 按原合同重验与发射。失败不得发布，保留上一份已验产物。
4. **隔离复用。** 规则版本、参数、用途、父代、源码与工具身份绑定 ABC 来源及上游查询键。对象复用还要绑定真实 ABC、请求和后端配置。核重开、改动、撤销与坏件恢复。冷建禁用旧种子与分层缓存，正式认证不接收实验件。

## 3. 首个实验如何选

**r1 已交付。** [1490](../../plans/archive/1490-ace-mir-hotspots.md) 在未改写的直接 AC 上调查重复计算、所有权操作、分配复制及标量替换等机会。T-04 接 1483 的原配置与 `speed` 对照，核 [Rust HIR 降级](../../../crates/lowering/src/hir_adapter.rs)、受检 MIR 和实际指令，排除后端已消除的工作。诊断计数与无探针计时分开。

**复核结果。** [1520 T-03](../../plans/1520-aace-native-baseline.md) 在 AAC 的 3,825 个 MIR 函数中核出 656 处求长，同块同一视图重复为零。1491 缺少入围项。保留原始反例与变换约束。

### 文本长度复用的判定

[`use_matches_suffix`](../../../aac/semantics/instances/instances_types.at) 是调查起点。[1490 T-04](../../plans/archive/1490-ace-mir-hotspots.md) 的 F14 模板探针实测调用 17 次、七处求长共 103 次，无模板对照均为零。两臂各重验 3,828 个已发射单元，206 个函数含 656 处求长，同块同一视图重复均为零。[筛选结论](../../reports/plan-1490.md)为零条规则，1491 暂无入围项。不同借用、临时槽及集合投影中的取出与归还都可能使复用失效。

| 必须核对的条件 | 无法证明时的行为 |
|---|---|
| 同一基本块内，第一次读取必定已成功执行，两次读取使用相同的未变值，结果槽仍有效 | 不跨分支、回边或潜在失败路径提前求值。槽名相同不能证明值相同。 |
| [StrLen](../../../crates/av-core/src/mir.rs) 计算 Unicode 标量数，`StrLenBytes` 计算 UTF-8 字节数 | 保留各自指令。以“你好”分别得到 2 和 6，另测空串、ASCII 和非 BMP 字符。 |
| 两次读取之间没有可能改写值的调用、写入、别名、移动、释放、借用结束或重复绑定 | 中止复用。首轮排除集合投影、可变别名和跨借用范围的推理。 |
| [集合运行库](../../../crates/collections-runtime/src/lib.rs)调用的 [ac_rt_text_scalars](../../../crates/text-runtime/src/lib.rs) 可能进行校验、触发错误或输出 `TEXT-SCALARS` 跟踪 | 禁止消掉可观察的检查、跟踪或预算影响。若不能保持这些行为，该候选不启用。 |

文本候选只允许替换后一次结果计算，保留视图构造、借用结束和释放。纯标量候选也须证明位宽、溢出与 trap 一致。所有权候选须核实最后使用，不能凭源码中出现 `.clone()` 就消除复制。

<a id="ordinal"></a>

### 先减少中端自身的重复查表（1540 已定量否决）

[1540 r2](../../plans/archive/1540-aac-mir-text-ordinal-index.md) 已完成 [ABC 编码](../../../aac/mir/base_abc.at) 文本常量请求内索引的完整实现、功能/边界对照与 47/47 绑核计量（[报告](../../reports/plan-1540.md)）。在真实生成器工程上，该索引达成 1,675/1,675 命中、将查表比较由 1,492,395 降至 19,789 且生成 ABC 与前端五件逐字节一致，但实际编译器 `M_AB/aac` 墙钟仅降 **2.798%**（用户 CPU 降 2.10%，`M_AB/e2e` 降 2.399%），远低于预登记 ≥10% 门槛且未超噪声底（3.011%）。已按 §5 定量否决并彻底移除 `base_abc.at` 候选代码、恢复原路；离线查表审计与计量框架保留入仓。随后 [1521 r2](../../plans/archive/1521-aace-bridge-codegen.md) 也完成 48/48 绑核对照并维持默认 `speed + backtracking`。

<a id="aac-hotpaths-2027"></a>

### 2027-01-01 AAC 全仓自编译画像与新优先顺序（1561 → 1562）

2027-01-01 在 Spark 上对完整 76 模块自编译（`301.13 s`、`28,569` 个 100 Hz 样本）采样确认：`lower_base`/`verify_base`/`base_abc` 合计仅占 **1.83%**，真正主导 AAC 自身编译耗时的是四处显式算法/系统调用瓶颈：
1. **`desugar_source.at` 按模块全树扫描（35.22%，~106 s）**、`binding.at::take_step` / `domains.at` 每步 `mono_ms()` 系统调用（**11.11%**，~33.5 s；原生 Cranelift 小工程占 **29.0%**）与 **`core_hir.at::enum_item_named` 全树枚举线性查找（4.75%，~14.3 s）** → **[PLAN-1561](../../plans/archive/1561-aac-compile-hotpaths.md)** 已完成并归档（[报告](../../reports/plan-1561.md)）：Spark `cpu15-18` 42/42 绑核配对 `M_AB/aac` **-23.27%**、76 模块 `B_AB/s_project` **-37.25%**（1,477.9 → 927.5 s，RSS +0.00%）、ABC 100% 逐字节一致，`mn_pio_clock_mono_ms` 30.00% → 0.02%。
2. **`aace_gen_parser.at::p_hint` $O(N^2)$ 线性去重（19.72%，~60 s，占解析 47.5%）** → 下一项推进 **[PLAN-1562](../../plans/1562-aace-parser-hint-index.md)**（`auto-parser` 生成器模板 + 重生成 `auto-lang` 前端，保持 CST/AST 与 ABC 逐字节一致）。

两案完成后，再回到原后端路线 **1485 → 1486 → 1488 → 1489 → 1492 → 1522**。

## 4. 最小验证矩阵

| 观察面 | 正例 | 反例与通过条件 |
|---|---|---|
| 变换本身 | 同源原始 MIR、关闭和开启规则的 MIR、命中位置及次数、重验后的结果 | 构造前提刚好不成立的邻近样本，确认零误改。故意交付错误候选须被验证器或独立行为断言捕获。 |
| 真实执行 | 用同一份新 Gen2 分别关闭、开启规则编译同一工程，追踪 ABC、对象、链接与 ARM64 ELF 运行 | 核值、输出、首错、事件、异常与最后释放。覆盖多字节、别名、写入、分支与越界，独立预期为准 |
| 复用与恢复 | 同一输入重开、切换规则、局部修改、撤销、缓存损坏后重建 | 替换父件、SDK、对象或摘要，确认拒绝或按合同重建。失败后重读旧良品 |
| 自举 | 已验上一版 AAC 隔离生成含本次实现的试验 Gen1，开关两组各自生成 Gen2、Gen3 | 核真实父子摘要及规则命中。同组 Gen2/Gen3 比较 Compiler、Boot 与对应 ABC，跨组核语义和诊断 |

M7/M8 已验原有自举与工程能力。新候选的全链复验、净仓 SDK 与三路恢复归 [1522](../../plans/1522-aace-optimized-bootstrap-recovery.md)。固定组和专项入口见 [1491 §6](../../plans/1491-ace-mir-local-transform.md)。

## 5. 怎样判断值得保留

按[共同门槛 M](v06-ace-performance-roadmap.md#gates)预选真实负载的运行时间或分配字节，固定后端，每臂至少 10 个有效样本。主指标中位降 ≥10%、端到端改善超过噪声、编译时间和峰值中位增幅各 ≤5% 才推荐。另报实际命中、动态操作、分析与重验成本。无净收益保留原路径和否决证据。

中端定案后再考虑是否启动 1521 核验后端配置。1492 在同版上对实际保留的项目做单项、组合和回退对照，分别报告编译器与用户产物的收益。
