---
plan_id: PLAN-1492
status: drafting
feature_name: ace-gen1-combined-evaluation
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P1
depends_on: [PLAN-1483, PLAN-1484, PLAN-1485, PLAN-1486, PLAN-1487, PLAN-1488, PLAN-1489, PLAN-1490]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary, auto-ac/mir-native-cache]
current_step: 0
total_steps: 6
---

# [PLAN-1492] 两方向组合复验、按场景取舍与 M7 交接

## 0. 变更摘要

统一复建已通过单项验证的候选，回答一次改动、一批验证和重复使用时分别值得采用什么。保留失败和无收益结论，交给 M7 重放。此案不切换产品或公开默认配置。

## 1. 目标

在同一代码与同一批输入上量出 Cranelift 配置、各项流水线改动、Auto 中端的独立贡献及相互影响。给出可复建的组合、适用范围、资源代价、回退路径和未证明事项。

## 2. 架构方案

以 1481 的实际实验入口编排，不另造一套测量系统。以正式 debug 原路为锚点，release 为外部参照；实验对照共用同一制备子程序。只组合已经验证、身份兼容的实现。禁止把不同提交的百分比相加、用后端对比替代中端消融或拿用户产物代替自举验收。

## 3. 技术栈

`tests/aac-gen1/examples/gen1-cycle.rs`（1481 拟增）、`src/{mode_diff,preparation_cache,lib}.rs`、`src/bin/{gen1-worker,gen-next,aac-cert}.rs`、事件消费者及 ARM64 实链。输出维护在本案、`docs/guides/gen1-build-modes.md` 和专项路线，代码仅改复跑与差分测试。发现生产缺陷交原责任范围修复并重测。

## 4. 需求分析与背景调查

[专项路线与依赖](../design/strategy/v06-ace-performance-roadmap.md#order) · [测量约定](../design/strategy/v06-ace-performance-roadmap.md#measure) · [Cranelift 专题](../design/strategy/ace-cranelift-optimization.md) · [仓库总览](../specs/overview.md) · [Gen1 交付合同](../specs/auto-ac/aac-service-boundary.md)。代码审计基面 `master@595d7013f1`，仅本仓 Spark Linux ARM64。生产默认 RACE，显式 AACE。M6 同文件改动串行对齐，不改变 M6～M8.5 签收或现有认证。

[后端路线 §5–6](../design/strategy/auto-native-backend-evolution.md#ace-native-performance)、[中端 §5](../design/strategy/ace-middle-end-optimization.md)、[认证](../specs/auto-ac/aac-certification.md)及 [Design 78](../design/78-v06-aace-and-product-architecture.md#bootstrap)规定代际出口。1483～1490 的结论为硬依赖。1490 选出候选时追加 1491 的已审结论；无合法候选时用 1490 的具名否决说明 1491 不适用，保持 1491 未实施。未启用项须有具名的否决、无合法候选或不适用依据。缺证、未执行和未闭正确性问题不得作否决或通过。若无可合并候选，仍复验原路和失败原因。

## 5. 详细设计

1. **同源复建。** 从已验主线重新核对各案适用范围、配置和规则版本、清单兼容、预算、对照开关、M6 新交点、真实功能集及资产来源。不复用已删材料。先锁样本、批次数、拒绝集、权重、误差和上限。原路无法在当前快照复现时先补可比对照，不能拿 1449 数字作分母。
2. **最少可辨组合。** 固定流水线，选一个合格的原生候选 C、一个中端规则 M，测 `00/C0/0M/CM` 四格。若日常与批量选出不同的 C 分别测。核每格实际 ISA、改写命中、对象生产者和 ELF。每项流水线改动 P 在原路单开，再从最后组合逐项关闭；有依赖的项固定共同前提后比较。无合法 C/M 时缺格具名不适用，不为填表复活已撤销改动。
3. **归因。** 原始绝对时间分别记 `T00, TC0, T0M, TCM`。各格用同批配对墙钟计算。每轮先求差再报分布，不混用不同样本的百分比。同后端开关的差为该规则在此条件下的贡献。用 `TCM − TC0 − T0M + T00`（秒）描述交互，报告噪声、逐项回退及最慢样本。确认缓存初态相同。额外制备成本为正且每批有节省时才报向上取整的平衡批数，另用相邻批次实际回放核择优变化。无交点或超预算须如实注明。
4. **独立判定。** 每格重跑短迭代和批量。分表报告构建编译器、用户工程编译到各自终点、用户产物启动和执行，P50/P90、CPU、全链峰值、增量、两层命中、对象、代码段和同等剥符号 ELF。判清 Gen1 自身受益和用户对象实际采用；精确标出无覆盖、失败与拒绝。隔离实验、原有 debug、v3 release 和 comparison-only。
5. **移交。** 更新指南的复建、适用条件、退化项和显式回退命令。交 M7 版本化规则、种子/工具与输入指纹、独立样本、缓存预期和失败清单。M7 必须在 AAC 追到实际变换和产物，同配置内核 Native 三代固定点、逐代语料、AA2R 自译与无 Auto 种子恢复。M8 测隔离真实工程，M8.5 再做跨平台与切换。本案不授予自举资格。

### 规范增量

无。汇总独立证据和拟采用范围，沿用上游已沉淀契约。不因推荐自动变更公开默认、认证或缓存协议。若需切换或扩大范围，明确列为待决。

## 6. 测试设计

work 待跑。按 1481 和[指南](../guides/gen1-build-modes.md)重建工具，T-02 扩展内部 `--suite combined`。固定组按本案及组合共享触面选择。两模式及合格实验通道各用匹配消费者，正式目录互为同源兄弟。

~~~bash
set -e
cargo build --offline --locked --release -p ace-aac-gen1-conformance --example gen1-cycle
(ulimit -s 32768 && target/release/examples/gen1-cycle --suite combined --root "$P/combined")
for mode in debug release; do
  export AAC1053_GEN1_DIR="$P/$mode" ACE_GEN1_MODE="$mode"
  cargo test -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 --test spec_param_hir -- --test-threads=1
  cargo test -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend m4::checked_events -- --test-threads=1
done
cargo test -p ace-aac-gen1-conformance --bin aac-cert --bin gen-next
cargo t ace-native ace-aac-gen1 ace-aac-bridge ace-aac-frontend
~~~

| 编号 | 组合入口与辨别项 | 预期 |
|---|---|---|
| V-01 · AC-01 | 正式与各有效格，五例、拒绝、溢出和 trap、工程事件、文本与集合；刻意调换规则/配置、改 ABC 或诊断位置 | 比较器确实报错，合法输入逐例符合独立预期。权限、资源、异常清理和拒绝顺序不变 |
| V-02 · AC-01 | A 冷→暖→B→A，编辑、签名、撤销、损坏、重启、部分发布失败、并行取消后重试 | 两层命中与实际跳过匹配；错件未被消费，保旧且下一次真正重开成功 |
| V-03 · AC-02 | 四格、单项及逐项移除，强冷和可复用批、真实函数体编辑与撤销 | 同源分母一致。核各段、进程树、等待时间和字节，以及每项在组合中的净贡献 |
| V-04 · AC-03 | 实际 Worker、事件、gen-next 和 `aac-cert` 的 evaluate 与 emit-cs 两入口，显式切回原制备件 | 只有合规 v3 release 通过 Gen1 认证准入；实验 debug、旧件、对照遭拒，回退后原路样本可复跑 |

若有中端和共享降级改动，补 `ace-lowering`、适用 AV/运行库组和 1491 命中验证。单次跨模式测试不能覆盖内部实验。M6 已合回的消费者按当前入口实跑。正式压力与整仓批量分别遵循原规则。

## 7. 验收标准

- AC-01 · work · V-01/02 每个可用组合通过独立期望，语义、缓存误接纳、未授权调用、假成功与泄漏各 0。每个缺格均记录原因与覆盖差额。
- AC-02 · work · V-03 每个拟保留项有同提交单项与组合贡献。沿[冻结值](../design/strategy/v06-ace-performance-roadmap.md#gates)判定，参考 D 首结果 P90 或峰降 ≥15% 且另一项与冷建退 ≤5%，B 整批中位降 ≥10% 且峰退 ≤5%，M 同配置运行或分配降 ≥10% 且整轮超噪声改善、编译与峰退 ≤5%。不达标时不推荐该用途。
- AC-03 · work · V-04 两个认证入口各有正反例，原路回退至少 1 次成功。短迭代、批量、峰值和用户产物各有结论或明确限制，M7/M8 接收者可由仓内输入重建，未宣称后续里程碑通过。
- AC-04 · review · 独立按 §6 分辨真实成功与错误对照，漏项、债务、告警和 Spec 影响有结论，未闭阻断为 0。
- AC-05 · merge · 冻结并集、主线落点与归档可追溯，核清证据和目录，未知残留为 0。

## 8. 执行步骤

仅授权起草。确认后按[工作流](../design/strategy/v06-ace-performance-roadmap.md#workflow)从最新已验 master 建 `~/autostack/.wt/lang-1492/auto-lang`（`plan-1492-dev`），登记 `P=~/autostack/plan-artifacts/plan-1492`。不得在树内创建链接。

- [ ] T-01 · work · 逐案核 1483～1491 结论，在 §7 冻结配置表、基线、样本和实际消费边界（V-01～04，AC-01～03）。
- [ ] T-02 · work · 接 T-01，扩展 §3 驱动和 `mode_diff.rs`，先做各格真实身份、错误控制和撤销（V-01/02，AC-01）。
- [ ] T-03 · work · 接 T-02，按 §6 命令复测组合和逐项关闭，核上游消费者、认证与回退（V-03/04，AC-02/03）。
- [ ] T-04 · work · 接 T-03，完成 §5 分表、指南复建与 M7 移交清单，从全新 P 子目录复跑一组推荐或原组合（AC-01～03）。
- [ ] T-05 · review · T-04 后独立逐条复核 AC-01～03 和 §6 反例、实际消费者、未跑项、告警与规范增量，记录冻结提交和结论。修复退回原树重验（AC-04）。
- [ ] T-06 · merge · T-05 通过后复验冻结并集，核真实子项与批量回归到期，合回 master，更新本案[路线条目](../design/strategy/v06-ace-performance-roadmap.md#order)、报告与适用 Spec，归档并按 guard 和登记清理专树、分支与材料（AC-05）。

## 9. 复审记录

`stage: new` · `PLAN-1492 r1` · `outcome: pass`（草案编制） · `next: work`（用户确认及前置满足后）。未执行、未复审，无性能结论。work 在 §7 追加命令、样本、首败、重试与排除，独立复审在此绑定提交、反例与处置。

## 10. 待澄清事项

无产品切换授权。T-01 由本案确认可组合项，缺少可比输入则先重建。若所有变体皆无净收益，交复测结果、原配置和具名限制。
