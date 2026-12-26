---
plan_id: PLAN-1487
plan_revision: 1
status: drafting
feature_name: ace-demand-lowering
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26

priority: P2
depends_on: [PLAN-1484]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/closures-function-production, auto-ac/linux-native-platform, auto-ac/aac-service-boundary]
current_step: 0
total_steps: 6
---

# [PLAN-1487] ACE · 保留整程序检查并按需构造可达函数单元

## 0. 变更摘要

先量 Spark Gen1 直接 AC 中有多少函数完成第二次降级后被裁掉。只有这部分工作足够大、且能在构造单元之前证明跳过它不影响诊断和授权时，才试按需生成。按需范围限于本次构建的单元生产。

## 1. 目标

保持完整受检模块、授权、实际发射集合及符号顺序稳定，减少无用的单元 MIR 构造和驻留。量出编辑到正确结果、批量验证与峰值内存的净收益。不能证明等价时保持全量路径。

## 2. 架构方案

`CheckedModule` → 原整模块降级 → 原平台能力授权 → 从完整事实推导所需单元 → 按原定义次序构造 → 原布局和跨单元接口核验 → ARM64 发射、链接与验证。先分别计算两份清单做差分，计时时仅执行选定路径。保持串行构建，不引入运行时延迟编译。

## 3. 技术栈

Rust，`ace-lowering`、`ace-native`，受检 HIR 定义编号与 MIR 调用边，现有 `ace-aac-gen1-conformance` 和 AArch64 ELF 工具。构建内只读事实、访问标记和有界工作队列。

## 4. 需求分析与背景调查

- [规范概览](../specs/overview.md)指向[单函数生产](../specs/auto-ac/closures-function-production.md)、[Linux 原生平台](../specs/auto-ac/linux-native-platform.md)和[Gen1 准入](../specs/auto-ac/aac-service-boundary.md)。接[Cranelift 专题 §4](../design/strategy/ace-cranelift-optimization.md)、[后端路线 §5.2](../design/strategy/auto-native-backend-evolution.md#ace-native-performance)与[实施顺序](../design/strategy/v06-ace-performance-roadmap.md#order)。
- `595d7013f1` 的 `crates/native/src/linux_lang.rs::build_stdlib_ac_linux_inner` 已先运行 `lower_checked_closures`，再由 `driver.rs::authorize_reachable_platform_imports` 从入口和初始化按调用、创建闭包等边判定授权。找不到根时有原有保守授权规则。`platform_route` 取决于整个模块的 host imports。
- `closures_driver.rs::units_from_checked_with_platform` 仍先降级所有定义，平台路径再经 `prune_units` 保留入口、全局或初始化单元及导入闭包。其根、按名匹配和导入集合与授权图不同。`crates/lowering/src/hir_adapter.rs::lower_function_closures_unit_with` 还检查定义种类并从目标体全部表达式收集引用，整模块成功无法单独证明逐单元必成功。
- 硬依赖 PLAN-1484 的工作量、两轮裁剪与拒绝差分结论，可接受该案否决索引。缺少可用事实不得假定已交。仅改 auto-lang 的 Spark ARM64 `debug` 制备，沿用 1481/1483 同源对照。与 M6 及 1485～1489 排开共享文件，不改 RACE 默认、显式 AACE、认证或 M6～M8.5 出口。

## 5. 详细设计

1. **确定收益上界。** 在 1484 后的实际主线上记录候选定义 D、原最终有序清单 R、各函数降级成本与同时持有量。估算完全消除 D 中未入 R 的生产成本所能节省的上限。全可达样本也保留，用来测额外图开销。上限不足且无独立峰值收益时可直接否决。
2. **先对图，不跳工作。** 在 `closures_driver.rs` 按原平台规则用受检定义身份追踪入口、全局和初始化根、直接调用、所有单元导入、闭包创建与捕获环境。保留原匹配的别名与顺序。用访问标记终止环，对照原路径每个导入、根、选中符号和次序。非平台、歧义、动态目标不全或缺事实时整次走原路径并计数。
3. **证明可跳过。** 在 `hir_adapter.rs` 清点逐单元额外拒绝点，包括目标种类、引用、环境、类型、能力、资源和首次失败位置。只对能由同一受检快照证明这些条件的域启用。按原次序保留必须执行的检查，无法覆盖时在跳过前选原路径。已遇到的错误直接报告，禁止重跑另一条路来消掉错误。
4. **按需生产。** 在 `linux_lang.rs` 原授权后，仅为证明完备的可达定义调用逐函数适配器。核对实际生成的导入与已证边，意外差异中止发布。保留全部适用布局、环境与签名核验，再按原符号顺序发射。整模块与新图的内存计入峰值。图随请求释放，编辑、撤销都重算。
5. **隔离干扰。** 关闭对象复用、中端和并行单测本项。若 1486 已交，再单独验热缓存重开、边新增和删除时依赖失效，保持无关对象可复用。向路线与 1492 交实际适用域、否决项、原路成本及退回方法。

### 规范增量

无。保留全部诊断、原始权限判定、可见函数、MIR/ABC、ABI、缓存与执行契约。发现必须改变上述行为时中止该候选，记录差异。

## 6. 测试设计

全项待执行。work 负责 V-01～05，review 独立复查，merge 验冻结并集。沿用[同源测量](../design/strategy/v06-ace-performance-roadmap.md#measure)与[专树分工](../design/strategy/v06-ace-performance-roadmap.md#workflow)。若 T-01 已能定量否决，T-02～04 复核边界、上界与原路径，候选专属检查列不适用。

| 用例 | 输入与入口 | 关键观察 |
|---|---|---|
| V-01 / AC-01 | 在 `closures_driver.rs` 新增最小图，含孤岛、互递归、同后缀、仅初始化或全局为根、仅由 `CreateClosure` 到达的函数 | 逐个给出预期符号，另与原裁剪核对。环终止且节点无重复。故意漏闭包边让差分失败，歧义走原路 |
| V-02 / AC-02 | `build_stdlib_ac_linux_for_target_traced` 传入含未调用平台辅助函数的包，再从入口真实调用它。另用真实 Gen1 缩窄 `AAC1448_REQUEST_CAPS` | 未调用声明不扩大授权。可达且缺权时在 authorize 报 `mn.unsupported.host.unauthorized`，零对象、零链接。恢复后新建并运行 |
| V-03 / AC-02 | 完整源码中未调用函数含未定义名，单元级另造非法定义种类、接口缺失或环境不匹配；并列原本准许剪掉的不可布局辅助函数 | 核原首错阶段、代码和位置。原可剪样本不新增拒绝。错误不发布，旧良品仍能读取。图层模拟输入不能冒充真实源链 |
| V-04 / AC-01、02 | 可达调用增删、签名编辑、撤销和进程重启，真实观察 `lower_function_closures_unit`、发射与缓存读写 | 新增边指向当前实现，删除后旧件不参与链接。核重开结果、清理及覆盖率。发射数相同不抵作少降级 |
| V-05 / AC-03 | 1481 拟增 `tests/aac-gen1/examples/gen1-cycle.rs`，真实函数编辑含 Cargo 重编、预期拒绝和重建/复用批量 | 比较首次结果、峰值及整批时间，核五例 14/257/43/17/42、`missing_name` 位置 23..35、ABC、AV 与 Worker 行为，报告原路占比 |

运行 `cargo t ace-lowering ace-native ace-aac-gen1`、`cargo test -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 -- --test-threads=1` 及 `cargo test -p ace-av --test conformance --features ace-av/test-case-batch av_closures_source`。共享验证器受影响补 `ace-av`。若 Windows 工具仍阻断原生组，按[1449](../reports/plan-1449.md)列未跑并直跑 Spark 子集及新增用例。

## 7. 验收标准

- **AC-01 · work** 记录 D、R、实际逐函数降级数及全部保守执行原因。采用时至少一个真实 Gen1 样本少降级 ≥1 个函数，命中域逐函数生产数等于原可达数，最终有序集合零差异。无可省工作以实测清单否决。
- **AC-02 · work** 原始整模块降级与授权均实际执行。正反例零误剪、零额外授权、零错误发布、零未解释差异，首错、失败后恢复与资源余额均可核。反例未闭则撤回候选并复验原路。
- **AC-03 · work** 按[选型门](../design/strategy/v06-ace-performance-roadmap.md#gates)先校准后冻结。日常参考首个正确结果 P90 或峰值降 ≥15%，另一项与冷建各退 ≤5%。批量参考整批中位降 ≥10%，峰值退 ≤5%。按全样本计入图开销及回退，纯计数改善可判否决。
- **AC-04 · review / merge** 独立复核选择范围、实际派发、拒绝与上界。冻结提交影响组与必要交点验清，归档及材料清理可核。缺证据保持待验。

## 8. 执行步骤

确认后从 Spark `master` 建 `~/autostack/.wt/lang-1487/auto-lang`，分支 `plan-1487-dev`。登记 `~/autostack/plan-artifacts/plan-1487/` 与任务，簿记留主检出。

- [ ] T-01 work · 接 1484，在 `linux_lang.rs` 对 V-04/05 实测 D 与 R 差额及上界，冻结选型门，AC-01/03。
- [ ] T-02 work · 接 T-01，在 `closures_driver.rs` 对图，在 `hir_adapter.rs` 清点额外拒绝点，V-01～03，AC-01/02。
- [ ] T-03 work · 接 T-02，仅对证明完整的域接入 `linux_lang.rs` 按需生产，否则交定量否决，V-01～04，AC-01/02。
- [ ] T-04 work · 接 T-03，按 §6 跑适用组与 V-01～05，核保守路径、全量恢复与组合干扰，AC-01～03。
- [ ] T-05 review · 接 T-04，同树独立重放漏边、未调用错误、缩权和编辑恢复，核遗漏、债务、告警及格式，AC-01～04。
- [ ] T-06 merge · 接独立通过，核冻结并集与批次到期，合回 `master`、更新路线和报告、归档，守卫 clean 后清理专树及材料并对账，AC-04。

## 9. 复审记录

`stage: new` · `PLAN-1487 r1` · `outcome: pass`（草案）· `next: work`（待用户确认及 1484 结论）。未实施、未实测、未复审。确认时登记批准快照，后续记录命令、输入、计数、首败、重放、排除、分段时间与独立裁定。

## 10. 待澄清事项

T-02 由 lowering 与 Native 负责人证明单元拒绝点是否能在不生产函数体时完整复现。无法证明则缩至已证域或否决。不得凭整模块与单元均称 MIR 就直接替换，更不能据此更改授权范围。
