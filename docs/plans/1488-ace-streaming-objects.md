---
plan_id: PLAN-1488
status: drafting
feature_name: ace-streaming-objects
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P2
depends_on: [PLAN-1483]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/linux-native-platform, auto-ac/mir-native-cache]
current_step: 0
total_steps: 6
---

# [PLAN-1488] Spark 单线程分批发射与流式释放

## 0. 变更摘要

核实峰值出现在哪个阶段。以原串行实现为对照，先试提前释放已消费 MIR，再单独比较将已验对象分批交给链接暂存的效果。此案固定单线程。

## 1. 目标

降低 Gen1 制备期间的最大同时驻留量，维持原有对象顺序、完整性、全局资源上限、失败优先级、发布及回滚。记录额外 I/O、文件数和耗时，给 1489 一个可核查的在途上界。

## 2. 架构方案

在完整授权与跨单元检查之后，提取包装所需的最小事实并按原顺序消费单元。分别打开“消耗后释放”和“已验对象进入私有暂存”两项。只在第二项启用时改链接输入的持有方式。不开新链接器、不自动切换后端。

## 3. 技术栈

Rust 所有权与作用域、ELF64 AArch64、LLD、`crates/native/src/{linux_lang,link_driver,config}.rs`、`crates/av/src/elf_admission.rs`。观察 `tests/aac-gen1/src/direct_ac.rs` 和制备器的真实子进程。兼容 1486 已交时的恢复对象。

## 4. 需求分析与背景调查

[专项路线与依赖](../design/strategy/v06-ace-performance-roadmap.md#order) · [测量约定](../design/strategy/v06-ace-performance-roadmap.md#measure) · [Cranelift 专题](../design/strategy/ace-cranelift-optimization.md) · [仓库总览](../specs/overview.md) · [Gen1 交付合同](../specs/auto-ac/aac-service-boundary.md)。代码审计基面 `master@595d7013f1`，仅本仓 Spark Linux ARM64。生产默认 RACE，显式 AACE。M6 同文件改动串行对齐，不改变 M6～M8.5 签收或现有认证。

[1483](1483-ace-cranelift-config-trials.md)之后按峰值占比启动。`build_stdlib_ac_linux_inner` 当前保持 `units` 与 `Vec<ObjectInput>`，发射后还读 `uses_net`。`link_arm` 对包装、函数及支持对象核实际未定义符号与机器号，再检查归档，交 `link_elf_inner`。`MAX_LINK_INPUT_BYTES` 为 128 MiB，现有对象加包装和含库累计检查不能按批清零。优先核内存主因是否为前端、全模块 MIR、单元集、对象或链接子进程。若对象不在峰值上，不凭字节相加声称可省。

## 5. 详细设计

1. 先画各阶段存活区间。冻结对照、在途对象字节上限 W、最大件数 K、暂存文件与磁盘上限及单个超窗合法对象处理。将单对象、缓冲副本、库和链接器占用分开计。超窗时先排空再单件处理并记录，禁止把实验窗变成更小的语言资源门。
2. `linux_lang.rs` 核所有入口、接口、网络导入、平台与错误通道。保持原始授权和布局校验。按索引消费 MIR，保留跨单元使用者真正需要的事实，确认最后引用离开时才释放。先让对象继续走旧链接器以隔离单元释放收益。
3. 仅峰值值得继续时，在 `link_driver.rs` 共用原校验与事务。私有暂存的索引、长度、摘要与导出来自已准入输入，逐件核 `check_elf_unit` 与真实导入，保有独立符号串，避免借用已释放载荷。保持支持对象、wrapper、归档及链接参数顺序，校验和交给 LLD 的字节必须相同。禁止同路径替换、重复写出或在链接前重新收集全量对象。准备不足则显式停止此实验。
4. 逻辑输入预算按原阶段累计核验，窗口清空不返还累计配额。延后发布至全部输入、库、链接、成品与收据通过。处理失败时沿用原首错、取消、保旧、孤立本轮暂存及明确的清理错误。重试不能读取上一轮半件。冷对象与命中对象使用同一入口。
5. 输出每轮实际峰值、活单元数、在途件数与字节、最大单件、累计字节、读写放大和临时磁盘峰值。若只把峰值移到链接子进程或 I/O 得不偿失，撤掉相应改动。

### 规范增量

无。仅验证内部持有期及私有暂存策略，现行 [Linux 合同](../specs/auto-ac/linux-native-platform.md)与资源、验件、发布语义保持。路线单列是否适合并行。

## 6. 测试设计

work 全部待跑。按 1481 与 [1449 指南](../guides/gen1-build-modes.md)准备 ARM64 运行库、工具与两模式。T-02 在 `tests/aac-gen1/examples/gen1-cycle.rs` 扩展 `--suite streaming --root "$P/stream"`，T-03 在 `link_driver.rs` 邻近测试和现有显式 Spark 目标补负控。

| 编号 | 入口与输入 | 可判定结果 |
|---|---|---|
| V-01 · AC-01 | 串行原路、只提前释放、只分批暂存、组合；窗口 1 件/多件，单件超过 W，含平台及闭包清理 | 有序输入摘要和实际链接参数一致，单件例单独计，无整批重新驻留。网络/清理隐式导入仍可解析 |
| V-02 · AC-02 | 合成长度在累计上限前后 1 B、恰等于上限，跨批加包装及库；真实链接时错机器、缺运行库定义、换暂存件 | 等值过预算层，超限为 `link-input`，坏件在链接前拒绝。分别核预算函数和真实入口，非 ELF 小样不能冒充成功 |
| V-03 · AC-02 | 第 k 件写失败、取消、LLD 超时、收据发布失败与清理故障 | 无虚假成功，旧良品哈希不变且重开可运行，准确区分已提交后的清理错误，修复后下一轮成功 |
| V-04 · AC-03 | 真实 Gen1、编辑/撤销、固定批，若 1486 已保留则加命中与未命中 | 行为及错误次序与原路一致，独立核整树峰与实际等待时间 |

~~~bash
cargo test -p ace-native --test spark_elf_1391 -- --ignored link_and_publish_recovery --test-threads=1
cargo test -p ace-native --test spark_runtime_1404 -- --ignored stdlib_round_trip --test-threads=1
cargo test -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 -- --test-threads=1
cargo t ace-native ace-aac-gen1 ace-aac-bridge
~~~

`stdlib_round_trip` 需 `M35_RUNTIME_DIR` 和 `M35_X86_RUNTIME_DIR` 分别指向本案准备的 ARM64 与 x86-64 归档目录。后者仅为错机器拒绝样本，不执行 x86 产物。保留原 ignored 和平台条件。上述集成只作旁证，必须从 Gen1 实际路径命中新入口。若共享链接入口已接 M6 静态库，补重放已交的正常及拒绝路径。

## 7. 验收标准

若 T-01 证明上限不足，AC-01/02 仅复核原路径、对照灵敏度与否决依据，候选专属检查逐条标明未实施和不适用。缺测或正确性故障不能作为无收益结论。

- AC-01 · work · V-01 对照的单元、对象、输入顺序与结果零未解释差异。普通窗口同时在途 ≤K 件且 ≤W 字节，合法超窗最多单件独占，峰值与大件可复核。
- AC-02 · work · V-02/03 累计预算绕过、坏件误用、无主暂存与隐式回退各 0。每种注入保留首次结果和恢复后的消费记录。
- AC-03 · work · 按[判据 D](../design/strategy/v06-ace-performance-roadmap.md#gates)冻结，本案主看整树构建峰值下降 ≥15%，首个结果 P90 与冷建各退 ≤5%。单列磁盘上限与增量、批量代价。局部活字节下降不足以采纳。无空间时交实测上限和否决，逐项注明未实现。
- AC-04 · review · 独立按 §6 分辨真实成功与错误对照，漏项、债务、告警和 Spec 影响有结论，未闭阻断为 0。
- AC-05 · merge · 冻结并集、主线落点与归档可追溯，核清证据和目录，未知残留为 0。

## 8. 执行步骤

仅授权起草。确认后按[工作流](../design/strategy/v06-ace-performance-roadmap.md#workflow)从最新已验 master 建 `~/autostack/.wt/lang-1488/auto-lang`（`plan-1488-dev`），登记 `P=~/autostack/plan-artifacts/plan-1488`。不得在树内创建链接。

- [ ] T-01 · work · 核 `linux_lang.rs` 与 `link_arm` 的峰值区间和 1483 数据，预登记 W、K、单件规则、I/O 限额与首错顺序（V-01/04，AC-01/03）。
- [ ] T-02 · work · 接 T-01，先改 `build_stdlib_ac_linux_inner` 的持有顺序及实验驱动，跑 V-01/04 的单项（AC-01/03）。
- [ ] T-03 · work · 接 T-02，按 §5 在 `link_driver.rs` 验暂存和累计校验，故障注入 V-01～03（AC-01/02）。若无优化空间，T-02/03 限核原路峰值、预算与否决依据。
- [ ] T-04 · work · 接 T-03，按 §6 重放真实消费者与 V-04，保留或撤销单项，交 1489 在途上界与残余风险（AC-01～03）。
- [ ] T-05 · review · T-04 后独立逐条复核 AC-01～03 和 §6 反例、实际消费者、未跑项、告警与规范增量，记录冻结提交和结论。修复退回原树重验（AC-04）。
- [ ] T-06 · merge · T-05 通过后复验冻结并集，核真实子项与批量回归到期，合回 master，更新本案[路线条目](../design/strategy/v06-ace-performance-roadmap.md#order)、报告与适用 Spec，归档并按 guard 和登记清理专树、分支与材料（AC-05）。

## 9. 复审记录

`stage: new` · `PLAN-1488 r1` · `outcome: pass`（草案编制） · `next: work`（用户确认及前置满足后）。未执行、未复审，无性能结论。work 在 §7 追加命令、样本、首败、重试与排除，独立复审在此绑定提交、反例与处置。

## 10. 待澄清事项

T-01 核归档、对象、MIR 各自贡献。无法保证链接实际读取同一字节则不启用分批暂存。未证明有界持有时不得据此开启并行。
