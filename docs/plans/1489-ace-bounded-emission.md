---
plan_id: PLAN-1489
status: drafting
feature_name: ace-bounded-emission
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P2
depends_on: [PLAN-1488]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/linux-native-platform]
current_step: 0
total_steps: 6
---

# [PLAN-1489] Spark 直接 AC 的有界并行发射与确定性回收

## 0. 变更摘要

只对已经通过授权、接口与布局要求的独立函数试验并行。固定 1488 的内存边界和单一原生配置，独立测队列、并行计算及串行提交的净效果。

## 1. 目标

用少量工作线程缩短首次结果或批量等待。内存受控、错误顺序稳定、所有工作能收回，线程数对语义、ABI、权限、缓存和发布结果无影响。

## 2. 架构方案

在 `crates/native/src/linux_lang.rs::build_stdlib_ac_linux_inner` 的串行单元循环旁设置实验调度。串行完成授权和全体接口检查。调度线程发放有序票号与字节配额，独立工作线程只产本单元结果。协调者按原序验收、提交缓存与送链。保留原循环作独立对照。

## 3. 技术栈

Rust 有作用域的线程、有限队列、每线程 Cranelift 状态、ARM64 ELF、1481 的独立计量。接口落在 `crates/native/src/{linux_lang,closures_lower,link_driver}.rs`，需要拆分时新增私有调度模块。测试仍在 Spark ARM64，运行库、链接器及线程以外并发固定。

## 4. 需求分析与背景调查

[专项路线与依赖](../design/strategy/v06-ace-performance-roadmap.md#order) · [测量约定](../design/strategy/v06-ace-performance-roadmap.md#measure) · [Cranelift 专题](../design/strategy/ace-cranelift-optimization.md) · [仓库总览](../specs/overview.md) · [Gen1 交付合同](../specs/auto-ac/aac-service-boundary.md)。代码审计基面 `master@595d7013f1`，仅本仓 Spark Linux ARM64。生产默认 RACE，显式 AACE。M6 同文件改动串行对齐，不改变 M6～M8.5 签收或现有认证。

[1488](1488-ace-streaming-objects.md)须交在途上界与失败回收方案。若流式接线被否决，仅在传统路径也证明完整持有与额外排队受限后才可试。当前逐单元生成 `ObjectInput`，串行顺序既决定输入位置也决定首个错误。1485、1486 若已采纳，必须核各自状态所有者、命中路径与失败原子性。

## 5. 详细设计

1. 以 1481 数据估计可并行关键路径，量单件大小分布、线程栈、Context 常驻、重排和暂存成本。候选为 1、2、4 个工作线程，按实机预算事先删去超限档并说明依据。分别对照原串行和同调度单线程。不得改变 Cargo jobs 或同时跑另一组计量。
2. 入队前预留件数、在途字节与工作区预算。对最前尚未完成的票号保留推进空间。大件单件排空执行，额度不足先背压。保留每次累计输入、期限与取消预算。不可安全预估的任务保持串行并显式记录，禁止无界等待结果队列或隐性扩大配额。
3. 只共享验证过的不可变事实和可安全共享的 ISA，ObjectModule、Context、符号、重定位及计时器线程隔离。核真实 Rust 类型约束，不绕过安全边界。命中和新发射结果同序入账。缓存提交、包装、库检查、链接与发布由单一所有者掌握，线程不得独立发布成功。
4. 后序先失败时停止派发无关工作，保留判明最小失败序号所需的前序工作。外部取消/超时执行既有优先级；停止领取、通知阻塞者、等待所有持有者退出、释放额度、清理暂存。记录首次错误与清理错误，未收回不算成功。不得假设 Cranelift 能在任意指令中断。
5. 比较各档墙钟、CPU、排队、阻塞、峰值、错序深度、冷缓存与实际命中分布。每个函数仅按一次工作计时，不能把各线程 CPU 相加当墙钟。量不可重叠部分并交 1492。

### 规范增量

无。实验只改变内部调度，沿用原确定性和[发布合同](../specs/auto-ac/linux-native-platform.md)。不引入公开线程档位，不修改 `ace-perf` 串行规则。交付时在路线写明适用范围及回退到原串行的方式。

## 6. 测试设计

work 待跑。T-02 增加可控调度测试及 `tests/aac-gen1/examples/gen1-cycle.rs` 的 `--suite parallel --root "$P/parallel"`。按 1481 复建，固定实际输入、同一准入快照、相同预算与配置。T-03 接入下一组反例。

| 编号 | 输入与入口 | 判定 |
|---|---|---|
| V-01 · AC-01 | 原循环、单线程队列及每个可用并行档。强制逆序完成、混合大小、同名异 owner、闭包与平台导入 | 一次消费每个票号。独立核有序符号、对象、重定位、链接清单与真实返回值；随机包装字段按本轮绑定核对 |
| V-02 · AC-02 | 队列满时卡住第 0 件，再放行；一个单件大于窗口；额度边界 ±1；缓存命中夹杂未命中 | 用栅栏证明真正重叠与背压，无死锁及静默超额。记录最大工作数、活字节、重排队列，终态全部归零 |
| V-03 · AC-02 | 第 5 件先失败，第 2 件稍后失败；已入队、正发射、待提交时取消；写盘或链接失败 | 非取消例首错与原路均为第 2 件，取消不得伪报完成。线程、许可和临时文件清零，旧件可读，重试成功 |
| V-04 · AC-03 | 每档重放同一真实编辑、拒绝、撤销、冷批与暖批 | 记录独立结果、进程树峰值、CPU 与墙钟，线程改变不改变应命中的对象 |

~~~bash
cargo test -p ace-native --lib -- --test-threads=1
cargo test -p ace-native --test spark_elf_1391 -- --ignored link_and_publish_recovery --test-threads=1
cargo test -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 -- --test-threads=1
cargo t ace-native ace-aac-gen1 ace-aac-bridge
~~~

另按适用性重放 1488 的累计预算与归档、1486 的重复键与损坏恢复。外层测试串行，内部并行用栅栏与实际并发数证明。不得减少既有压力样本。

## 7. 验收标准

若 T-01 证明上限不足，AC-01/02 仅复核原路径、对照灵敏度与否决依据，候选专属检查逐条标明未实施和不适用。缺测或正确性故障不能作为无收益结论。

- AC-01 · work · V-01 每档至少三种强制完成顺序，丢失、重复、跨函数污染和未解释差异各 0。至少一档观察到同时工作 ≥2 才可主张并行。
- AC-02 · work · V-02/03 所有边界和故障均在原预算内收束，超配、错序首诊、发布半件与悬挂线程各 0。单件排空单列。故障后实际旧件及新重试可运行。
- AC-03 · work · 按[D/B](../design/strategy/v06-ace-performance-roadmap.md#gates)按对照实测在测候选前冻结。参考日常首个结果 P90 降 ≥15%，冷建与峰值各退 ≤5%，或批量总中位降 ≥10% 且峰值退 ≤5%。不达标、无可行内存档或上限不足时给出定量否决，维持串行。
- AC-04 · review · 独立按 §6 分辨真实成功与错误对照，漏项、债务、告警和 Spec 影响有结论，未闭阻断为 0。
- AC-05 · merge · 冻结并集、主线落点与归档可追溯，核清证据和目录，未知残留为 0。

## 8. 执行步骤

仅授权起草。确认后按[工作流](../design/strategy/v06-ace-performance-roadmap.md#workflow)从最新已验 master 建 `~/autostack/.wt/lang-1489/auto-lang`（`plan-1489-dev`），登记 `P=~/autostack/plan-artifacts/plan-1489`。不得在树内创建链接。

- [ ] T-01 · work · 核 1488 的权属和上界，冻结 §5 的线程、字节、件数与调度对照（V-02/04，AC-02/03）。若无可行档，T-02/03 仅复核串行及否决证据。
- [ ] T-02 · work · 接 T-01，在 §3 入口与 `gen1-cycle.rs` 接有限队列、按序消费及状态隔离，核 V-01/02（AC-01/02）。
- [ ] T-03 · work · 接 T-02，接链接与缓存提交、异常收回路径，注入乱序、双错与取消，重放 V-02/03（AC-02）。
- [ ] T-04 · work · 接 T-03，执行 §6 命令及 V-04，保留合格档或撤销接线并验证原路，交 1492（AC-01～03）。
- [ ] T-05 · review · T-04 后独立逐条复核 AC-01～03 和 §6 反例、实际消费者、未跑项、告警与规范增量，记录冻结提交和结论。修复退回原树重验（AC-04）。
- [ ] T-06 · merge · T-05 通过后复验冻结并集，核真实子项与批量回归到期，合回 master，更新本案[路线条目](../design/strategy/v06-ace-performance-roadmap.md#order)、报告与适用 Spec，归档并按 guard 和登记清理专树、分支与材料（AC-05）。

## 9. 复审记录

`stage: new` · `PLAN-1489 r1` · `outcome: pass`（草案编制） · `next: work`（用户确认及前置满足后）。未执行、未复审，无性能结论。work 在 §7 追加命令、样本、首败、重试与排除，独立复审在此绑定提交、反例与处置。

## 10. 待澄清事项

T-01 由本案确认可测线程档与内存界限。若工作区不可隔离或无法维持原截止，不以加大预算继续实验。
