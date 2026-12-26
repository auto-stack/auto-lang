---
plan_id: PLAN-1491
status: drafting
plan_revision: 1
feature_name: ace-mir-local-transform
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26
priority: P1
depends_on: [PLAN-1482, PLAN-1490]
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary]
current_step: 0
total_steps: 6
---

# [PLAN-1491] Auto 中端 · 一条可关闭、可复验的受检 MIR 局部变换

## 0. 变更摘要

仅当 1490 选出一个合法热点时，验证一条函数内、基本块内的 Auto 规则。首先优化直接 AC 用来生成 Gen1 的程序，衡量 Gen1 处理同一验证集的收益。未达到保留条件时维持原路径，记录否决证据。

## 1. 目标

把决策、证明、候选生成和重验约束留在 Typed MIR 层。原生适配只负责接线、目标准入及发射。规则默认关闭，能独立启停并追踪命中、拒绝和代价。此处不宣称 AAC 已为用户程序实施变换。

## 2. 架构方案

受检 HIR → 原始降级、授权、可达性和单元准入 → 核原接口 → 只读受检 MIR → 可选单规则 → 新 MIR 重验、布局与全体接口复核 → 有效对象键 → CLIF、对象、ELF → Gen1 真实消费。关闭时保持原行为。AV、CTE、A2R、A2C 保留原路径。

## 3. 技术栈

Spark Linux ARM64，`ace-lowering`、`ace-av-core`、`ace-native`、`ace-aac-gen1-conformance`。语言规则只依赖现有 Auto 类型、所有权、效果与控制流事实，无 Cranelift、LLVM 或目标专有类型。暂不引入 SSA 框架、机器后端、跨块推理或内联。

## 4. 需求分析与背景调查

- 依据[路线分工](../design/strategy/v06-ace-performance-roadmap.md#order)、[中端专题 §2–5](../design/strategy/ace-middle-end-optimization.md)、[Design 43 §3.1](../design/43-ac-av-typed-mir-and-abc.md#ace-mir-clif)、[规范总览](../specs/overview.md)、[Place 与清理](../specs/auto-av/place-ownership.md)、[单元缓存](../specs/auto-ac/mir-native-cache.md)、[Gen1 准入](../specs/auto-ac/aac-service-boundary.md)和[认证合同](../specs/auto-ac/aac-certification.md)。
- `595d7013f1` 的 `crates/native/src/linux_lang.rs::build_stdlib_ac_linux_inner` 在 `check_closures_interfaces` 后逐单元 `emit_unit_elf_for`。此处没有现成的中端改写或直接 AC 函数命中证明。原驱动的 language、platform 与接口/发射入参有差异，必须保留各阶段实际参数。
- `crates/av-core/src/mir_verify/mod.rs` 中 `verify_mir` 返回持有模块副本的只读 `CheckedMir`，`validate_mir` 只返回统计。结构合法亦可能算错值。须分别核凭证、额外复制成本和实际行为。
- 依赖 1490 实测首选与 1482 配置身份，沿用 1481、1483 输入和对照。与 1484～1489 涉及相同的单元、缓存或发射改动串行，开工时按实际合入结果复核接点。1482 负责身份协议，本案仅消费其规则版本及参数轴。

## 5. 详细设计

1. **先定规则。** T-01 按 1490 写明唯一操作、匹配形状、读写槽、类型与位宽、已证明的前置条件、失效点、热点样本和绝不改写的邻近输入。固定独立期望与撤回办法。未知别名、重绑定、写入、调用、移动、释放、借用结束或跨分支均保守放弃。不能由字符串相同或槽号相同推断值相同。
2. **只改获准单元。** 在 `crates/lowering/src/mir_opt.rs`（拟新增，由 `src/lib.rs` 显式导出）接收只读受检输入。先核原程序及接口，原错误照报。仅匹配成功后为该函数生成新候选，记录规则版本、来源、命中位置、放弃理由和暂存峰值。分析、复制、再验证及释放受原预算、截止和取消控制。拒绝不明前提时保持原指令。真正的取消、超时和验证失败须按原通道失败。
3. **重验后才替换。** 对新模块重新 `verify_mir`，按当前 `crates/native/src/closures_lower.rs::admit_layouts_platform` 和 `closures_driver.rs::check_closures_interfaces` 等效条件重做目标布局与全体接口检查。核 owner、入口、签名、闭包环境、导入、权限、错误边、源码位置及清理顺序。失败保留规则和反例，不发布本轮候选，旧良品可显式重开。不得转用旧凭证、旧布局或伪装成功。
4. **恢复与消费。** 在 `tests/aac-gen1/src/{lib,direct_ac,preparation_cache}.rs` 沿用 1482 内部配置，只有显式 debug 实验可开。制备查询键在降级前含源闭包、后端、规则开关、版本及参数，命中不强制降级。新建后将实际依赖、受检输出摘要、配置和产物绑定进收据。若 1486 已交，对象键同步绑定有效规则与本单元受检结果，跨函数只依赖实际读取的接口，恢复逐层核验。若未交，明列函数复用未启用。禁止旧清单代证新配置。
5. **决策。** 保留 debug/release 两种模式、release 认证要求、RACE 默认与 AACE 显式启用。未获益时撤下候选接线或维持禁用并记录复现方式。合并更新[专题路线](../design/strategy/v06-ace-performance-roadmap.md#order)，交 1492 复验，M7 再由 AAC 实际应用并验同配置固定点，M8 验工程，M8.5 才做跨端替换。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-service-boundary.md` | 若保留实验入口，从仅记录原生配置扩到显式单规则、重验、有效依赖摘要和恢复拒绝条件，原公开与认证入口不变 | 防止旧产物或错误候选冒充当前受检结果 | AC-01、AC-02、AC-03 |

若否决且无接线留存，复审将 SD-01 记为不适用，仅交实验结论，不把未交契约写入 Spec。

## 6. 测试设计

下表均待执行。按[制备指南](../guides/gen1-build-modes.md)显式补构建 `--bin ace-aac-bridge`，准备两模式、目标运行库、链接器及 1481 复跑入口。新增规则测试放 `mir_opt.rs`，实际命中探针放 `tests/aac-gen1/tests/spark_gen1.rs`，新增独立测试目标时须在对应 `Cargo.toml` 注册。

| 验证 | 输入、入口及独立断言 | 关联 |
|---|---|---|
| V-01 | 1490 最小正例及真实热点分别核原始、关闭、开启 MIR，验证后进入实际 ARM64 ELF。正例命中数按 T-01 冻结，邻近反例 0 次误改。若为文本，核空串、ASCII、“你好”标量 2 和字节 6、非 BMP、集合投影、UTF-8 检查与跟踪。若为标量，核同宽与异宽、溢出、除零、短路、首次 trap 位置 | AC-01 |
| V-02 | 注入非法原输入、坏槽候选、异签名或环境及可通过结构验证的同型错值。分别在原门、重验、接口检查及独立值断言被捕获。核写入/别名、越界、取消、权限拒绝、预算边界、异常出口及最后释放。比较事件顺序、诊断与余额 | AC-01、AC-02 |
| V-03 | 共用缓存根跑关→开→改规则版本→改函数体→撤销→重启→关，另做强冷建。交换摘要、清单或对象，注入发布失败，检查新结果来源、旧件可用、清理及下次重开实际载荷。按层核命中与失效，未受影响单元有复用时核实际未发射 | AC-02 |
| V-04 | 用 `mode_diff::compare_compile_observations` 比对同 debug 开关，核 1481 五例、`missing_name` 与真实消费方的报告、位置、ABC、AV 值、原生结果、退出及清理。错 ABC、偏一位置、错值均须检出。release 独立重放，debug 仍拒绝认证 | AC-02、AC-03 |
| V-05 | 1481 同源交错测原配置、仅调 Cranelift、仅开规则、两者均开。固定后端算规则增益、固定 MIR 算后端增益。分列实际命中、动态操作与分配、分析/复制/重验代价、编辑到结果、批量及资源。配置若被 1483 具名拒绝，保留原配置开关对照并明确组合未验 | AC-03 |

work 和 review 跑 `cargo t ace-lowering ace-native ace-aac-gen1`，验证器、文本运行库或清单消费者受影响时补 `ace-av`、`ace-runtime`、`ace-aac-frontend` 等实际组，Windows 专用 `ace-aac-syntax` 不在本次平台范围。另跑 `cargo test -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 -- --test-threads=1`。按原条件设好 `M35_RUNTIME_DIR`，并导出 `ACE_LINUX_TEXT_OBJECT="$M35_RUNTIME_DIR/libac_text_runtime.a"` 指向本案同版 ARM64 文本库，再跑 `cargo test -p ace-native --test spark_runtime_1404 -- --ignored text_imports collection_ownership collection_error_cleanup --test-threads=1`。后两例各返回 42、分配与释放相等、存活为零。它们只旁证运行库，V-01 的直接 AC 命中须另验。

## 7. 验收标准

- **AC-01 · work** 明确一条规则及可复验前提。V-01 正例实际命中，误改 0，开启、关闭与独立预期语义差异 0。V-02 污染均被相应检查捕获，拒绝无误发射。
- **AC-02 · work** V-02～04 所有真实路径无错用缓存、越权、错误发布或泄漏，保旧后实际重读成功。关闭后恢复原行为，旧格式不获得实验身份，认证边界不变。
- **AC-03 · work** 按[共同量法](../design/strategy/v06-ace-performance-roadmap.md#measure)预先冻结 V-05 主指标。[M 参考线](../design/strategy/v06-ace-performance-roadmap.md#gates)为同配置目标运行时间或分配字节下降 ≥10%，整轮改善超过噪声，编译时间及峰值内存增幅各 ≤5%。无收益允许否决，错误或缺测不能冒充通过。
- **AC-04 · review** 独立从热点追至实际执行件，重放 V-01～05，复核等价、归因、拒绝与 SD-01。未关闭的正确性问题阻止保留候选。
- **AC-05 · merge** 冻结受影响组并集及实际消费者核验通过，落地适用规范、结论、报告及归档，按实核对清理和批量回归触发条件。

## 8. 执行步骤

用户确认且依赖满足后从 Spark `master` 建 `~/autostack/.wt/lang-1491/auto-lang`，分支 `plan-1491-dev`。遵守[专树及证据规则](../design/strategy/v06-ace-performance-roadmap.md#workflow)，计划进度留主检出。

- [ ] T-01 work，依赖 1490 首选和 1482。复核合入的实际入口，固化 §5 唯一规则与 V-01～02 的样本、预期及 V-05 量法，关联 AC-01、AC-03。
- [ ] T-02 work，依赖 T-01。在 `crates/lowering/src/mir_opt.rs` 实现只读匹配、候选与重验，按 V-01～02 核原始错误、正反例和故障，关联 AC-01。
- [ ] T-03 work，依赖 T-02。按 §5 在 `linux_lang.rs` 及 Gen1 制备路径接线，核 V-01～04 的真实发射、恢复和消费者，闭合 AC-01、AC-02。
- [ ] T-04 work，依赖 T-03。跑 §6 固定组与 V-05，记录采纳或否决结果。若撤下接线，复验最终关闭状态和原合同，闭合 AC-03。
- [ ] T-05 review，依赖 T-04。独立复审冻结提交与实验快照，重算 V-05 并复核反例、规范和未验项，裁决 AC-04。
- [ ] T-06 merge，依赖 T-05 通过。按 AC-05 验冻结并集、合回 master、更新路线、沉淀适用规范和报告，归档后按守卫清理专树与材料。

## 9. 复审记录

`stage: new` · `PLAN-1491` · `plan_revision: 1` · `outcome: pass`（仅编制）· `next: work`（用户确认且 1490 有唯一合法首选、1482 已交）。依据 `595d7013f1` 与 §4 设计。实施、试验及独立复审未执行。

## 10. 待澄清事项

规则由 1490 依据实测选择。若无合法候选，向 1492 交否决依据，保持本案未实施，不虚勾任务。若须扩大到跨块或改变预算、权限、认证，work 停止该项，先修订方案并取得确认。
