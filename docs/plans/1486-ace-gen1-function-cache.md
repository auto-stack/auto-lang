---
plan_id: PLAN-1486
status: drafting
feature_name: ace-gen1-function-cache
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P1
depends_on: [PLAN-1483]
supersedes_spec_components: [docs/specs/auto-ac/mir-native-cache.md]
new_spec_components: []
touched_goals: []
affects: [auto-ac/mir-native-cache, auto-ac/aac-service-boundary]
current_step: 0
total_steps: 6
---

# [PLAN-1486] Gen1 直接 AC 的函数级 ELF 复用与精确失效

## 0. 变更摘要

整件制备未命中时，验证能否只重发真正受影响的 ARM64 函数对象。先计收益上限，再决定是否保留实验通道。

## 1. 目标

降低真实函数编辑、重启和撤销成本。把“命中”落实到没有再次构造 CLIF、没有调用机器码发射、链接确实读取了核验过的对象。保留授权、原始检查、接口准入、链接与结果判定。

## 2. 架构方案

整件制备键维持完整闭包。其未命中后，在受检单元和接口产生之后、`emit_unit_elf_for` 之前增加可关闭的查找层。优先复用现有 store 的分页、冲突处理与 ELF 检查。缓存不得授予权限、替代原始验证或持久化测试通过状态。

## 3. 技术栈

`crates/native/src/{linux_lang,closures_layout,closures_lower,cache,link_driver}.rs`、`crates/av/src/elf_admission.rs`、`tests/aac-gen1/src/{lib,direct_ac,preparation_cache}.rs`。ARM64 ELF64、ManagedStore、BLAKE3、1482 实际原生配置。不修改 Windows COFF 或原有 x86/ARM 控制台对象格式。

## 4. 需求分析与背景调查

[专项路线与依赖](../design/strategy/v06-ace-performance-roadmap.md#order) · [测量约定](../design/strategy/v06-ace-performance-roadmap.md#measure) · [Cranelift 专题](../design/strategy/ace-cranelift-optimization.md) · [仓库总览](../specs/overview.md) · [Gen1 交付合同](../specs/auto-ac/aac-service-boundary.md)。代码审计基面 `master@595d7013f1`，仅本仓 Spark Linux ARM64。生产默认 RACE，显式 AACE。M6 同文件改动串行对齐，不改变 M6～M8.5 签收或现有认证。

[单元缓存合同](../specs/auto-ac/mir-native-cache.md)及 `spark_object_1390` 已验证目标隔离。当前 `CoffMeta::for_unit_elf_target` 仍有固定 flags/backend/runtime 标签，Gen1 的 `build_stdlib_ac_linux_inner` 直接逐个发射。`closures_layout::unit_fp` 基于克隆后清空 spans 的 ABC 编码，要核目标适用性和成本。前置为 1483 结论，若 1484/1485 已交需按实际入口重定基线，冻结单一配置。与 1487、1491 的键边界串行协调。

## 5. 详细设计

1. **先分账。** 观察整件 miss 后变更函数比例、依赖扇出、逐对象发射时间和峰值。比较关闭、空库、热库和读写开销。禁止用重复打开整件代替对象命中。限定专树、P 内独立 namespace、可删除容量和逐次读写预算。
2. **键与可信来源。** 从当前受检结果计算 owner、逻辑符号、签名及环境布局、MIR 语义与编码版本、函数体、实际引用的类型/常量/静态数据、被调签名及重定位目标。逐项记录代码生成器实现与依赖指纹、Cranelift、有效 flags/分配器、CPU 特性、目标、ABI、运行库内容、授权条件、错误通道、调试及位置策略、中端规则版本/参数、变换后结果摘要。仅在证明位置无关后才可去 spans。若将来读到被调函数体或特化假设，必须纳入真实依赖。
3. **分开两层失效。** 整件键仍含嵌入全源的 preparer_digest。函数层单独绑定发射实现、锁与编译特性，不能直接用整件摘要让局部编辑全部失效，也不能删掉生产者身份。遇到不透明输入或身份不完整则禁用该项复用，记录原因。`--cold` 强制两层都绕过读取，另设仅测试的整件 miss 控制。装配、授权、手动回退及旧清单隔离仍照 1482。
4. **读、写和消费。** 先核 `admit_elf_unit_meta` 所需目标三轴。若现有键不能表达新域，新增隔离的版本和前缀，不重解释 `mn-elf 1`。用当前外部预期核清单、页、对象摘要、机器号、导出、导入及 RELA。结构检查无法证明任意指令语义，限本案受信本地生产者，不接外来裸对象。命中直接送同一载荷给链接器，包装、shim 与运行库独立核对。
5. **故障。** 坏件拒绝、隔离，按原策略冷重建，校验下一次重开。并发同键冲突不覆盖原件，暂存失败、取消、预算满均保留旧发布指针。记录已写页、活引用和回收结果。负收益撤回接线、保留可复跑结论。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/mir-native-cache.md | 原 ELF 单元域未覆盖 Gen1 closures，若保留则增列专用身份、真实跳过、强冷与坏件恢复边界 | 防止跨域错用 | AC-01、AC-02、AC-03 |

否决时不沉淀未交能力，复审清空对应影响字段。路线记录覆盖率与是否接入。

## 6. 测试设计

work 待跑。沿 1481 准备两模式与工具，T-02 扩展 `tests/aac-gen1/examples/gen1-cycle.rs` 的内部 `--suite objects --root "$P/objects"`。T-03 在 `crates/native` 已注册测试或显式注册的新目标补真实 closures；复用控制台检查作旁证。

| 编号 | 真实入口与控制 | 判据 |
|---|---|---|
| V-01 · AC-01 | 新库 → 仅整件 miss → 重启 → body-only → 撤销 → 双层强冷 | 已热且未改时禁发射探针不触发，命中对象摘要与链接输入逐个一致。独立 caller/helper/旁支三函数中只改 helper 仅重发 1，撤销命中旧对象重发 0。强冷全发射 |
| V-02 · AC-01 | 改签名并合法改调用者、错签名、改环境捕获、换版本、换配置、缩权 | 按独立依赖表精确失效，旁支复用。非法调用与越权在发射前拒绝，未命中不掩盖错误。真实 AACE 编辑另报变化集，不套三函数数字 |
| V-03 · AC-02 | 换机型、错符号、改 RELA/页/清单、同名换体、并发写入、取消、磁盘失败 | 拒绝错误载荷，未提交的代次不可见。旧件可运行；复原后首读重建、再次重开命中，无重复残留 |
| V-04 · AC-03 | 同配置开关，1481 成功/拒绝、真实编辑和批量 | 与双层强冷的 ABC、原生值、诊断、首错及清理一致；计键计算、验证、I/O、发射、链接、全链与峰值 |

~~~bash
cargo test -p ace-native --test spark_object_1390 -- --test-threads=1
cargo test -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 -- --test-threads=1
cargo t ace-native ace-aac-gen1 ace-aac-bridge
~~~

若改 ELF 验证器，追加 `ace-spark-av` 及实际使用方。保留 Spark 与原平台覆盖差异。

## 7. 验收标准

若 T-01 证明上限不足，AC-01/02 仅复核原路径、对照灵敏度与否决依据，候选专属检查逐条标明未实施和不适用。缺测或正确性故障不能作为无收益结论。

- AC-01 · work · V-01/02 逐键对账分母，命中与实际跳过一致率 100%，无陈旧复用。保留实现至少在一组真实 AACE 编辑证明未变对象被消费，非内联单变夹具满足 1/0 重发。
- AC-02 · work · V-03 错误对象、越权、半套发布和旧件损坏各 0。下一次读取与双层强冷结果一致。关闭实验仍能正常重建。
- AC-03 · work · 按[判据 D](../design/strategy/v06-ace-performance-roadmap.md#gates)先冻结。参考编辑 P90 或峰值降 ≥15%，另一项和冷建各退 ≤5%，另列批量、磁盘增长与拒绝 P90。仅高命中无净收益则否决。上限不足时交分解与定量否决，未实现路径均列未验。
- AC-04 · review · 独立按 §6 分辨真实成功与错误对照，漏项、债务、告警和 Spec 影响有结论，未闭阻断为 0。
- AC-05 · merge · 冻结并集、主线落点与归档可追溯，核清证据和目录，未知残留为 0。

## 8. 执行步骤

仅授权起草。确认后按[工作流](../design/strategy/v06-ace-performance-roadmap.md#workflow)从最新已验 master 建 `~/autostack/.wt/lang-1486/auto-lang`（`plan-1486-dev`），登记 `P=~/autostack/plan-artifacts/plan-1486`。不得在树内创建链接。

- [ ] T-01 · work · 复核 1483 与 `linux_lang.rs`，追实际依赖和缓存上限，冻结 V-01～04、负载、容量与 D（AC-01/03）。
- [ ] T-02 · work · 接 T-01，核 `cache.rs`、`closures_layout.rs` 的域隔离与键，新增对象实验及手写失效表，先跑 V-01/02（AC-01）。
- [ ] T-03 · work · 接 T-02，连接 §3 制备/发射/链接，验证真实载荷和事务恢复，跑 V-01～03（AC-01/02）。
- [ ] T-04 · work · 接 T-03，跑 V-04 和 §6 适用命令，逐项决定保留或撤销并核原路（AC-01～03）。若 T-01 已证无空间，T-02/03 仅核失效表和否决依据。
- [ ] T-05 · review · T-04 后独立逐条复核 AC-01～03 和 §6 反例、实际消费者、未跑项、告警与规范增量，记录冻结提交和结论。修复退回原树重验（AC-04）。
- [ ] T-06 · merge · T-05 通过后复验冻结并集，核真实子项与批量回归到期，合回 master，更新本案[路线条目](../design/strategy/v06-ace-performance-roadmap.md#order)、报告与适用 Spec，归档并按 guard 和登记清理专树、分支与材料（AC-05）。

## 9. 复审记录

`stage: new` · `PLAN-1486 r1` · `outcome: pass`（草案编制） · `next: work`（用户确认及前置满足后）。未执行、未复审，无性能结论。work 在 §7 追加命令、样本、首败、重试与排除，独立复审在此绑定提交、反例与处置。

## 10. 待澄清事项

T-01 由本案核可独立于嵌入源码变化的发射实现身份。若不能可靠隔离，停止跨编辑复用并报告边界，不放松身份校验。
