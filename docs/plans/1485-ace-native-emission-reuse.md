---
plan_id: PLAN-1485
plan_revision: 1
status: drafting
feature_name: ace-native-emission-reuse
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26

priority: P1
depends_on: [PLAN-1483]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/linux-native-platform, auto-ac/native-closures-source]
current_step: 0
total_steps: 6
---

# [PLAN-1485] ACE · 分测 ISA、布局与函数发射上下文的复用

## 0. 变更摘要

在 Spark Linux ARM64 串行制备 `debug` Gen1 时，分别验证共享同配置 ISA、传递已验布局、重置 Cranelift 上下文。每项先对照现有逐函数新建路径，再测保留项组合。允许全部否决。

## 1. 目标

减少实际重复创建、验证和分配，确保每个对象来自当前函数、当前目标和本次权限。验证多函数交错、发生错误和重复请求后，符号、重定位、诊断、trap、预算与清理保持正确。

## 2. 架构方案

每次构建持有不可变 ISA。有效布局只随不可变且已验的单元借用。串行发射循环独占临时上下文，每个函数仍有独立的 `ObjectModule`、声明与数据表。沿原次序链接真实 ELF，保持包装器、平台 shim、运行库及清单的生产边界。

## 3. 技术栈

Rust，`ace-native`，`ace-av-core::verify_mir`，仓库 `Cargo.lock` 锁定的 Cranelift 0.126.2（codegen、frontend、module、object），AArch64 ELF 与 LLD。无依赖升级。

## 4. 需求分析与背景调查

- 参照[规范概览](../specs/overview.md)、[Linux 原生平台 §7～8](../specs/auto-ac/linux-native-platform.md)、[闭包布局与环境](../specs/auto-ac/native-closures-source.md)、[Cranelift 专题 §2、§4](../design/strategy/ace-cranelift-optimization.md)与[分案顺序](../design/strategy/v06-ace-performance-roadmap.md#order)。闭包规范中的有限 COFF 域与 Spark 平台域分别验证。
- `595d7013f1` 的 `crates/native/src/linux_lang.rs::build_stdlib_ac_linux_inner` 经 `closures_driver.rs` 逐单元准入、`check_closures_interfaces` 再准入，`closures_lower.rs::emit_unit_elf_for` 发射前又准入。`admit_layouts_impl` 含 `verify_mir`，按 `language || platform` 和平台开关选择域。首轮 language=false，后两轮 true，三者并非总是等价。
- `closures_lower.rs::emit_admitted_for` 每函数调 `emit.rs::make_isa_for_target`，再新建 `Context` 与 `FunctionBuilderContext`，复制描述符，构造 CLIF 并 `define_function`、`finish().emit()`。`define_function` 含编译与对象内定义和重定位处理。既有收据不足以判定可节省的时间。
- 仅在 PLAN-1483 给出真实有效配置对照、1481 给出分项成本后试验。与 1484 无硬依赖，按证据排序，排开共同写入。仅改 auto-lang 的直接 AC 入口，不动产品 RACE 默认、AACE 选择、`release` 及认证、M6 外部调用和后续里程碑。

## 5. 详细设计

1. **ISA。** 按 1482 生效配置和目标构造一次，核 triple、CPU 特性、ABI、PIC、优化级和分配器，由各对象借用或克隆共享句柄。保留目标与运行库先验检查，按每个真实 ISA 读回，禁止用 Windows `make_isa_speed` 代替 ARM 证据。
2. **布局。** 让原准入结果携带只读单元和描述符，接口校验仍逐边执行。仅当 MIR 版本和内容、有效域、目标、授权、ABI 及错误通道均吻合才复用。跨域或变换后重新执行完整验证、布局与接口检查。保持固定数组、非法槽与不支持的捕获拒绝，外部缓存不能铸造准入结果。
3. **上下文。** 独立测 `Module::clear_context` 与成功 `FunctionBuilder::finalize` 后复用构造器。每轮重设签名和调用约定，清空编译结果。导入、块、栈槽、字面量、辅助函数与重定位归单函数。未完成 finalize、错误、取消时丢弃临时状态，下一次从干净对象开始。测超大函数后的容量驻留，必要时放弃复用。
4. **归因。** 固定原生配置与同一组受检单元，关对象缓存、中端和并行。每项与全关对照，另测采用组合。计数与低扰动计时分开，分列 ISA、布局、上下文、CLIF、机器码、对象完成和链接。记录实际保留范围与回滚方法，更新路线，向 1488、1489 交持有与释放边界。

### 规范增量

无。复用范围局限于单次构建，既有公开 API、清单、对象身份规则、MIR 和布局准入要求均不变。

## 6. 测试设计

按[统一测量](../design/strategy/v06-ace-performance-roadmap.md#measure)和[验证分工](../design/strategy/v06-ace-performance-roadmap.md#workflow)执行。全部待验，work 负责 V-01～04，review 独立复查，merge 重核冻结并集。实测上界足以否决的候选提交量化依据和原路径复验，其专属检查记不适用。

| 用例 | 实际入口与设置 | 预期与故障区分 |
|---|---|---|
| V-01 / AC-01 | 在 `linux_lang.rs` 增加同配置多函数、配置 A→B→A、请求值与实际 ISA 错配 | 逐对象读回。同次构建的目标及有效配置相同才共享，错配发射不得发布，重试 A 可用。shim 等单列 |
| V-02 / AC-02 | 在 `closures_driver.rs` 与 `closures_lower.rs` 交错平台宽标量和窄域单元，替换签名、捕获环境或非法槽 | 宽域合法件仍通过，窄域保留原拒绝。修改 MIR 后不得使用旧描述符，错接口在发射前拒绝，合法恢复无旧状态 |
| V-03 / AC-02 | 真正发射大小相间、不同导入/文本/闭包函数，在 CLIF 构造中途注入失败，再以同配置发射良品 | 逐对象对照新建路径的机器号 183、导出、代码和数据、重定位目标与加数。重链运行 43，另验溢出 trap 和原清理断言，受控失败保旧件 |
| V-04 / AC-03 | 1481 拟增 `tests/aac-gen1/examples/gen1-cycle.rs`，真实编辑到 Worker 返回，含拒绝、撤销与固定批量 | 五例值 14/257/43/17/42、ABC、报告与诊断位置全相符，重建及复用分列。上下文分配、峰值、对象大小与全链耗时可回溯 |

运行 `cargo t ace-native ace-aac-gen1` 及 `cargo test -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 -- --test-threads=1`。若原生组仍受 Windows 工具限制，按[1449](../reports/plan-1449.md)列未跑并直跑 Spark 子集及新增用例。另按准备条件显式跑 `cargo test -p ace-native --test spark_elf_1391 link_and_publish_recovery -- --ignored --exact` 与 `cargo test -p ace-native --test spark_runtime_1404 collection_error_cleanup -- --ignored --exact`，原用例不替代 V-03。

## 7. 验收标准

- **AC-01 · work** 对拟采用项核实次数。ISA 每次构建每种有效配置至多创建 1 次，布局每不可变单元每种相同有效准入条件只核 1 次，串行成功序列中复用的上下文实际创建次数少于发射函数数。失败重建、容量回收及未命中单列。
- **AC-02 · work** 新建与复用的全部同源产物零未解释差异，跨函数、配置及失败路径零状态串用。授权、接口、预算与清理正反例全符合预期，重试读取当前良品。
- **AC-03 · work** 按[选型标准](../design/strategy/v06-ace-performance-roadmap.md#gates)先量波动再冻结。D 参考编辑 P90 或峰值降 ≥15%，另一项与冷建各退 ≤5%。B 参考批量中位降 ≥10%，峰值退 ≤5%。列单项变化、组合边际收益、峰值驻留。不足以改善整轮者移除，保留数据和否决原因。
- **AC-04 · review / merge** 独立复核各项采用或否决、完整影响组与真实发射证据，冻结提交验收、合回与清理可追溯。未执行的必需用例保留待验。

## 8. 执行步骤

确认后从 Spark `master` 建 `~/autostack/.wt/lang-1485/auto-lang`，分支 `plan-1485-dev`。登记 `~/autostack/plan-artifacts/plan-1485/` 与任务，簿记留主检出。

- [ ] T-01 work · 接 1483，复核 `linux_lang.rs` 真实生效配置与 1481 计时，按 V-01/04 冻结成本、候选和回退界限，AC-01/03。
- [ ] T-02 work · 接 T-01，在 `emit.rs`、`closures_lower.rs` 单独对照 ISA 和上下文复用，记录否决依据或重置证据，V-01/03，AC-01/02。
- [ ] T-03 work · 接 T-01，在 `closures_driver.rs`、`closures_lower.rs` 独立验证布局传递，V-02/03，AC-01/02。
- [ ] T-04 work · 接 T-02/03，按 §6 跑影响组和 V-01～04，重放故障恢复与保留组合，AC-01～03。
- [ ] T-05 review · 接 T-04，同树独立重验宽窄域、失败后新函数和实际 ELF，检查遗漏、债务、格式与告警，AC-01～04。
- [ ] T-06 merge · 接独立通过，核冻结并集与批次到期，合回 `master`、更新路线和报告、归档，守卫 clean 后清理专树及材料并对账，AC-04。

## 9. 复审记录

`stage: new` · `PLAN-1485 r1` · `outcome: pass`（草案）· `next: work`（待用户确认及 1483 结论）。未实施、未实测、未复审。确认时登记批准快照，按实际提交补首败、重放、命令、选例数、排除、分段时间与独立结论。

## 10. 待澄清事项

T-01 由 Native 负责人逐项核实可省成本。若有效域不一致、状态无法安全复位或常驻容量抵消收益，则对该项保留逐次构造并记录证据。跨请求或跨线程共享可变上下文不在本案范围。
