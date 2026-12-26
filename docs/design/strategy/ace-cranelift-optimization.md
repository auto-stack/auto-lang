# ACE · 用 Cranelift 加快 Gen1 重建与开发验证

2026-12-26 · v0.6 专题设计，[Spark 分案与共同验收](v06-ace-performance-roadmap.md#order)已确认。[1481 基线](../../reports/plan-1481.md)已交，配置身份见[制备指南 §9](../../guides/gen1-build-modes.md#spark-identity)，性能选型归 1483。配套 [原生性能路线](auto-native-backend-evolution.md#ace-native-performance) · [Auto 中端](ace-middle-end-optimization.md) · [Gen1 构建指南](../../guides/gen1-build-modes.md)

**首先回答一个问题。** 修改 AACE 之后，用哪种 Cranelift 配置能最早看到正确结果？同一份 Gen1 如果要运行整批回归，最省时间的配置可能不同。因此同时记录一次修改的等待时间、跑完整批的总时间和构建峰值内存。

## 1. Spark 上的第一轮实验

沿用 [M5 复验](../../reports/plan-1467.md)的 Linux ARM64 路径。按[制备指南](../../guides/gen1-build-modes.md#2-前置与复建)准备运行库和优化过的制备器。干净工作树中，工具构建命令还要显式选择 `--bin ace-aac-bridge`，见 [1449 复建记录](../../reports/plan-1449.md)。同一源码版本内固定制备器、运行库、Worker、Bridge、链接器和目标 CPU。

**制备器的 Cargo 构建档、Gen1 的公开模式、Gen1 函数的 Cranelift 配置分开记录。** 实验仅作用于 `debug` 的直接 AC 函数对象。公开入口和默认值保持原样。`release` 继续由 A2R → rustc/LLVM 生成。

| 顺序 | 同模式内部配置 | 固定项与观察点 |
|---|---|---|
| 对照 | `none + backtracking` | 重放未改路径，核对调用链、ARM64 ELF、实际配置与同源结果。先记录自然波动。 |
| 优先验证 | `speed + backtracking` | 仅改优化级。分别量新增制备耗时、Gen1 运行节省和批量验证总时间。 |
| 快速重建 | `none + single_pass` | 仅改寄存器分配。检查发射时间、内存、溢出与搬移指令，以及生成的 Gen1 是否拖慢验证。 |
| 按需补测 | `speed_and_size + backtracking` | 有体积压力时和 `speed` 对照，分列代码段、对象、同等剥符号的 ELF 及执行时间。 |

每一行使用同一份源码闭包和独立输出目录。用同一个缓存根交替复用，另用强制冷建核对结果。若后端拒绝某项配置，报告目标和原因，不隐式改用其他配置。实验选择由受控测试入口显式传入，禁止把表中组合解析成第三种公开模式。

## 2. 让配置到达真正的发射点

| 层次 | 现有位置 | 配置约束与核对 |
|---|---|---|
| Gen1 制备 | [prepare_gen1_with_options / prepare_direct_debug](../../../tests/aac-gen1/src/lib.rs) → [build_configured](../../../tests/aac-gen1/src/direct_ac.rs) | 在选择直接 AC 时构造不可变的原生配置，保留原始对照。制备开始即绑定预期配置。 |
| 受检单元 | [build_stdlib_ac_linux_for_target_configured](../../../crates/native/src/linux_lang.rs) → [units_from_checked_with_platform](../../../crates/native/src/closures_driver.rs) | 透传目标、配置与中端版本。前端、授权、运行库、错误通道、调用约定及资源预算保持不变。 |
| 函数对象 | [emit_unit_elf_for / emit_admitted_for](../../../crates/native/src/closures_lower.rs) → [make_isa_for_settings](../../../crates/native/src/emit.rs) | 在创建 ISA 时应用配置，从实际 ISA 读回优化级和分配器，检查每个实验单元。保留原入口的冻结默认值。`make_isa_speed` 固定为 WinMsvc，不能用它证明 Spark 采用了 `speed`。 |

在首个正确性探针中故意让请求配置与发射配置不一致，要求在发布前失败。启动包装、平台 shim 和预制运行库的生产者另列，防止误把其中一个对象的属性当作全部函数的属性。

1482 通过 [gen1_codegen](../../../crates/native/src/gen1_codegen.rs) 在制备之前冻结请求，发射时逐一读取 ObjectModule 所用 ISA。原来的可选计时侧账继续单独使用。无侧账也必须核对每个函数。

## 3. 缓存与兼容

1. 原生身份至少包含目标、CPU 特性、ABI、Cranelift 版本、有效优化级、分配器、其他有效代码生成参数和中端变换版本。按规范化字段计算稳定身份。直接 AC 的 `rustc_args` 保持为空。
2. 原生身份贯穿 [KeyInputs、清单读写、缓存恢复与发布](../../../tests/aac-gen1/src/preparation_cache.rs)、制备收据、`tools.manifest` 的编译器键和 [admit_preparation](../../../tests/aac-gen1/src/lib.rs)。在启用了[函数对象缓存](../../specs/auto-ac/mir-native-cache.md)的路径同样入键。先查清实际命中层级，制备命中和函数复用分别统计。
3. 核对 `prepared_cached_at` 和[事件消费者](../../../tests/aac-syntax/src/m4_checked_events.rs)的进程内复用。相同目录、相同模式切换配置仍须重新核验。若需变更清单格式，先盘点 Worker、`gen-next`、`aac-cert`、独立消费者及[手写夹具](../../../tests/aac-syntax/examples/m4-checked-events.rs)，明确版本兼容再落地。不得让旧清单代表未记录的实验配置。原 v3 与 `release` 的认证要求保持。
4. 验证 A 冷建 → A 命中 → B 拒用 A 并重建 → 回到 A 可复用。再分别交换对象、清单与收据，覆盖进程重启、取消、坏缓存和并发发布。失败保留上一份可用产物，不能把旧结果当作本轮成功。

## 4. 判断下一处优化该做在哪里

当前收据中的直接 AC 合计包含 `lowering`、`authorize`、`units_admit`、`emit`。保留现有计时口径，在发射内部再拆出布局、ISA 与上下文构造、CLIF 构造、`define_function`、对象完成与写出。记录总墙钟、CPU 时间、真实峰值内存和在途对象字节。嵌套阶段不重复相加，重叠阶段以端到端墙钟为准。

| 主要耗时或峰值 | 下一项单独验证的改动 | 防止误判 |
|---|---|---|
| 重复降级、扫描或裁剪 | 先试模块定义索引与复用校验事实，再试减少克隆和提前计算可达集 | 对照入口、初始化、闭包边、诊断和权限。统计扫描、降级、可达及实际发射单元数。 |
| ISA、布局或上下文 | 在目标和参数相同时复用 ISA。仅在输入与校验条件完全相同时复用布局。逐函数重置状态 | 变换后失效、跨函数符号、重定位和故障恢复须有反例。 |
| 同时持有大量 MIR 和对象 | 比较串行、限制在途字节的分批发射与及时释放。若瓶颈在链接，单列链接工作 | 固定并行度与内存预算，验证对象顺序、可复建性及取消清理。 |

## 5. Spark 交付判据

- 短迭代覆盖真实函数体修改、首个有效结果、预期拒绝和撤销。[语义模块](../../../tests/aac-syntax/src/native.rs)通过 `include_str!` 嵌入。每次编辑和撤销都要重建受影响的工具，核实源码指纹与预期结果。总时间从修改开始，包含必要的 Cargo 重编、制备和 Worker 全链。Gen1 纯执行仅用于解释差异。
- 批量验证在同一源码版本上跑同一批用例，分列需重建与可复用的总时间。制备只计一次。明确列出覆盖与排除项，避免把跳过的样本算成速度提升。
- 复用 [mode_diff](../../../tests/aac-gen1/src/mode_diff.rs) 和 [Spark 正反例](../../../tests/aac-gen1/tests/spark_gen1.rs)，另补同一 `debug` 模式下的配置差分。逐例核对独立期望、诊断位置、报告、ABC、AV 值、原生结果与失败清理。重放 1449 的五例、`missing_name` 和真实消费入口。跨模式对照不能替代同模式对照。
- 按触面运行 [固定组](../../../scripts/test-groups.toml)，至少核对直接影响的 `ace-native`、`ace-aac-gen1` 及实际清单消费者。保留平台排除和未执行项。Gen1 计时单列，正式压力另按原 `cargo t ace-perf` 合同执行。
- 按[统一指标](auto-native-backend-evolution.md#ace-perf-metrics)分别给出短迭代、批量和内存的取舍。若只缩短局部发射、整轮未受益，保持默认值。向 M7 交付能复建的组合、原配置、变更原因和失败样本。按同一配置验证完整自举，M8 再验工程复建。
