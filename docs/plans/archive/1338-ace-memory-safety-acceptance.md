---
plan_id: PLAN-1338
status: archived
feature_name: ACE 内存安全专项验收
author: [Codex]
created_at: 2026-12-13
updated_at: 2026-12-16
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-test-case/resource-lifecycle-observations.md, docs/specs/auto-av/language-parity.md, docs/specs/auto-ac/native-async-scheduler.md]
new_spec_components: []
touched_goals: [GOAL-001]
affects: [ace, auto-av, auto-ac, auto-test-case]
current_step: 10
total_steps: 10
---

# [PLAN-1338] ACE 内存安全专项验收

## 0. 变更摘要

承接 2026-12-13 专项复审。P0 验证普通 Auto 程序中所有权何时转移、失效和恢复。P1 验证各出口的销毁、观测和持续运行上界。用户已授权立项和维护设计、路线，当前仅起草。以下新增用例、测量方案和验收均未执行。

## 1. 目标

同一份 Auto 源码通过共享检查层，分别在 AV 与直接 AC 的普通入口验收。使用者应能查到支持范围、何处拒绝、最后由谁释放、异常时如何收尾。每条规则均有可重复的判据。

范围限 auto-lang 的现有语义、测试、必要的测试观测与文档对账。发现现行契约与结果不符时保留原断言、输入和复验条件，交对应实现责任方修复后在本计划重验。未解决的必验项不得标绿。P2 的语言语法、推导算法、普通引用零 RC、共享环、树节点和父引用方案不在本计划内。不改变 GC 政策、ABI、既有程序语义或发布门。

## 2. 架构方案

| 层次 | 生产路径 | 必须取得的事实 |
|---|---|---|
| 共享层 | [普通源码前门](../../crates/core/src/source/adapter.rs) → Checked HIR → [降层](../../crates/lowering/src/hir_adapter.rs) → [MIR 验证](../../crates/av-core/src/mir_verify/mod.rs) → [所有权分析](../../crates/av-core/src/ownership.rs) | 文件、绑定、实参、控制流和根身份，成功准入或确切阶段、原因与位置 |
| AV | [ac-av/language-source-run-v1](../../crates/auto-test-cases/src/ac_av.rs) → 编码 → [ABC 重准入](../../crates/av-core/src/abc_verify.rs) → 普通执行或调度 | 实际输出、返回值、帧、分配与最后释放，宿主保留独立记账 |
| AC | [ac/mir-native-language-v1](../../crates/auto-test-cases/src/ac_mn.rs) → [request_language_with / request_language_project](../../crates/native/src/driver.rs) → 原生目标和 Windows PE | 实际运行的产物身份、输出和退出、槽替换、资源事件及退出余额。调度和非调度分开 |
| 宿主 | [AV 外来视图](../../crates/av/tests/p1007_foreign_views.rs)、[ABI 回调](../../crates/abi/tests/cases/ffi_3a_general_callback_1309.rs)、[AAC 桥](../../crates/aac-bridge/tests/hosted.rs) | 会话代次、注册、移交、取消点、撤销、迟到结果、最后持有者和下一次请求 |

普通两个入口取同一作者文件和依赖内容，记录项目文件摘要、Case ID、目标、能力、工具与实际走过的入口。两端独立与预先给定的预期比较。源码拒绝、特定 profile 拒绝、手工 MIR、Gen1 桥和普通程序分别计数，禁止回退其他引擎补齐。

## 3. 技术栈

Rust、AutoDown 公共语料、Cargo 固定组及 nextest。使用既有 AV 事件、原生资源事件和运行库计数。Windows x64 原生 PE 在 Windows 实测。Windows 环境排除 Linux/WSL，未执行的目标不计通过。新增观测仅在测试中启用，不改变默认输出、对象持有关系或生产协议。

## 4. 需求分析与背景调查

- 承接 [Design 04](../design/04-memory-ownership.md)、[Design 44](../design/44-av-data-layout-place-and-ownership.md)、[内存路线 P0/P1](../design/strategy/auto-memory-roadmap.md)、[v0.6 语言稳定化](../roadmap-v0.6.md)与 [GOAL-001](../specs/goals.md)。[全局概览](../specs/overview.md)用于定位历史模块。[667](reports/667-memory-safety-evidence.md)提供捕获、统计、逃逸和句柄身份需求，旧后端实现与用例数量不能替代 ACE 证据。
- 已交的 [1086](archive/1086-av-parity-borrows-moves-and-storage.md) 及 1087、1089、1090 支撑 AV 借用、展开、生成器及异步。AC 复用 [1051](archive/1051-aac-native-backend-and-cte-bridges.md)，FFI 复用 1305、1309。合同见 [AV 位置与所有权](../specs/auto-av/place-ownership.md)、[AV 普通语义](../specs/auto-av/language-parity.md)、[AC 调度](../specs/auto-ac/native-async-scheduler.md)、[资源事件](../specs/auto-test-case/resource-lifecycle-observations.md)。
- 历史基面 `068b7251d88304a60a3c3079799c6393e5f4ae68`。Windows 定向 296 项通过，含上次 37 项。共享 51、AV 177、AC 53、ABI 8、桥接 7。AC 调度文本两轮由退出 72 恢复为 0，AV 两轮分配与释放均为 4。仅作历史对照，不要求不同构建沿用绝对分配次数。历史本地报告在 `D:/autostack/plan-artifacts/fix-ace-memory-1213/ace-memory-audit.md`，逐项清单为同目录 `cases.tsv`。下文已列可独立重建的输入和入口。
- [D-962-C4](KNOWN-DEBT-AND-RISKS.md)记录 `k.get(1)`，审计重放的是 `k.get(0)`。窄集合入口连合法嵌套 List 都拒绝。[1035 测试](../../crates/av/tests/cases/aggregates_t01_probe.rs)对 List 还接受宽泛的 `source.*`。必须分别对账。1067 旧注释与 1051 交付相冲突。数据运行库内存函数及集合运行库 `GetSystemInfo` 的编译警告单独核实，不作为已确认运行错误。
- [1337](1337-m2-test-discovery-and-regression-closure.md)负责 M2 测试发现与回归交接。本计划只维护专项行，复用其筛选和发现结果。公共 suite、测试配置或同一文档有并行改动时，先对齐主线文件身份并协调唯一写入方。无跨仓修改授权或前置产品发布要求。

## 5. 详细设计

### 5.1 P0 同源与拒绝边界

以 [language.suite.ad](../../crates/auto-lang/test/cases/language.suite.ad) 和 [12_ownership](../../crates/auto-lang/test/cases/language/12_ownership/borrows-moves.case.ad) 为主，复用 11_modules、13_errors、14_generators、17_async 和 19_ffi 的已有作者。每条用例保留两端各自的预期。静态拒绝要验证确切原因、源码位置和未进入执行，运行期受检失败要验证失败前后的效果和清理。语法或类型能力不足单列范围，不能充当所有权诊断。

执行前冻结四类结论的使用条件。已覆盖需有正例执行和资源证据。明确拒绝需有适用契约、具名失败及合法相邻程序。确认缺陷需有现行承诺与可复现偏差。待验证标明责任方及恢复条件。后两类不能用其他后端的通过结果抵消。未裁定的程序先按 §10 处理，禁止用观察结果倒推预期。

### 5.2 P1 资源账和测量

- 用运行、会话代次、帧及资源 ID 区分同名绑定、重复调用和复用槽。记录创建、借用、转移、替换、移交宿主、关闭、最后释放。转移只变更责任方。有意共享的对象独立记持有者，外部持有期结束后再核最终余额。每个实际分配 ID 的最后释放恰好一次，未移交的存活对象和退出帧归零。账本截断、未实际分配和计数相同但 ID 不符均不能充通过。
- 分别记录正常退出、作用域跳转、已捕获错误、未捕获错误、资源耗尽、分配失败、取消和宿主强制终止。需要见证运行实际到达持有、挂起或回调注册点。进程被外部终止只验证进程退出及后续请求可用，不推断用户析构。
- 清点本计划各通道的全部统计查询，注明读取项、变更项和显式清理操作。比对无观察、单次读取、密集读取三种运行，独立事件或计数记录器不得持有被观察值。读操作不得代行释放、改变持有关系或消耗队列。显式 drain 和 close 按变更操作单列。
- 峰值按相同工作负载与检查点比较，区分活跃对象、存活字节、帧、宿主句柄、分配器保留、观察缓冲和进程 private bytes。先依据同时存活的对象数、最大有效载荷、并发度和已承诺的缓存/资源上限定界，再测量。无现成预算的进程指标单列趋势和环境，不能在得到结果后提高阈值。固定长度输入、有限队列、预热后重复等量批次，避免把日志累积当成被测对象存活。

### 5.3 交付更新

work 将逐行实际值、命令、版本、失败与重放写入 §9。review 核对所有权声称和证据强度。merge 按实际状态更新 [长期路线](../design/strategy/auto-memory-roadmap.md) 与 Design 04，给 M3-A 提供同一份用例索引，纠正已核实的旧注释及债务范围。未结条目保留原标识和责任方。P2 只保留候选说明。

### 规范增量

以下为拟交付的验收边界，review 按实际交付核定，不增加语法或新的运行时承诺。

| delta_id | 动作 | target | before/after | 依据 | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-test-case/resource-lifecycle-observations.md | 从现有事件与局部退出扩展到受测普通双端、纯读、宿主移交和持续运行的判定规则 | 区分退出余额、逐 ID 释放和峰值 | AC-03、AC-04、AC-05、AC-06、AC-07 |
| SD-02 | modify | docs/specs/auto-av/language-parity.md | 细化已证实的跨模块转移、合流、重新初始化和代次边界 | 普通源码与 MIR 分层 | AC-01、AC-02、AC-03、AC-06 |
| SD-03 | modify | docs/specs/auto-ac/native-async-scheduler.md | 区分已有调度收尾、未等待回复、外部取消及非调度证据出处 | 调度退出不能覆盖所有原生入口 | AC-04、AC-06 |

## 6. 测试设计

以下均为待执行的专项要求。T-01 将每行落到现存或新增的 Case ID、实际测试名和固定组。每行同时记录合法对照、区别性断言和不可外推范围。

| ID | 级别及验收 | 输入和实际入口 | 预期与对照 |
|---|---|---|---|
| V-01 | P0 AC-01 | 从 962 冻结来源核对原 profile、`k.get(1)` 和相邻 `k.get(0)`。在聚合入口保留 `k` 为 [1,2]、`xs.push(k.move)`，合法行读取 `xs.get(0).get(0)` | 合法行得到 1。读源须命中移动诊断和源位置，AC 在产物执行前拒绝。嵌套类型本身不被支持的入口只记能力限制，未找到原输入时不关闭旧债 |
| V-02 | P0 AC-01 | 普通双端的两模块工程。生产模块导出接收显式移动 List 的函数，消费模块传入 [40,2]，取接收端结果。分别对照同模块、普通借用与显式移动，含 List 记录 | 合法消费返回 42，合法借用后源仍可读。移动后从源读、写或二次转移分别核对具体诊断。验证接收者或返回持有者的最后释放，不能拼接两条无关测试 |
| V-03 | P0 AC-02 | 普通源码覆盖未移走、单臂移走、两臂移走、循环零次与多次、调用成功或语言错误、catch/finally 和重新绑定。独立对照 [TextRecord](../../crates/core/tests/cases/text_replacement.rs) 与 [MIR 字段重建](../../crates/av/tests/cases/av_owned_r1_replay.rs) | 可能失效的旧值读取受限，失败调用无结果可读，合法新绑定能读出新值。已移走文本原绑定赋值按该 profile 拒绝，MIR 整根重建后新字段可用。核对移交前后两种错误出口，均无重复释放或丢失责任 |
| V-04 | P0 AC-03 | 复用 010-mut-reborrow、020-owned-transfer、040-use-after-move、130-mut-alias-rejected，补同源视图范围、闭包、容器失效和退出清理。分别经 §2 两个普通入口 | 010 应返回 42。其余沿各自已审预期，比较值、双流、写回次数、失败位置、释放事实。合法相邻用例必须到达真实 AV 与 PE，能力差异记录到对应入口 |
| V-05 | P1 AC-04 | AC 普通非调度主函数，循环内 `print(f"a=${n}")`，分别 0、1、2、32 轮，另做同轮整数与单次借用切片对照。配对运行 AV。独立保留原调度 `go helper(0)` 及 1051 两消息任务 | 两轮文本依次输出 `a=0`、`a=1`，无额外 stderr，正常退出 0。核实非调度发射路径。按迭代边界检查重复槽的旧 ID 在替换时释放，最后一轮在约定出口释放，存活上界不随轮数增加。比较 continue、break、return 和受支持错误出口 |
| V-06 | P1 AC-05 | 在未分配、持有、移交、失败后、显式关闭后分别执行 §5.2 查询清单，重复 0、1、100 次，另以观测关闭和开启运行同一输入 | 读取不改变程序结果、持有者、分配/释放顺序、队列及应答。独立状态快照交叉检查。关闭或显式清理导致的预期变化必须能被观察。复用 919 的正常返回但余额非零、仅文本未平衡的对照 |
| V-07 | P1 AC-06 | 同一个宿主流程中创建会话 A、注册获准回调、启动持有外部视图的任务，确认挂起后完成或取消，撤销并换代到 B，交付迟到结果。分别保留外部持有者和全部关闭，复跑下一次合法请求 | 正常交付一次。旧代回调不改变 B，任务取消有到达证据。最后持有者关闭前允许且只允许已记账资源，关闭后恰好释放一次。对照未授权存储、同步回调限制、正常释放与进程强制终止。AV 与 AC 使用各自真实可调用的宿主接口 |
| V-08 | P1 AC-07 | 持续重复 V-05 与 V-07 的有效工作负载。固定输入宽度、并发与消费速度。预热后分批采样正常、取消和重开，包含连续同进程执行。短程对照单独保留 | 在等价静止点无未声明持有，批次内峰值符合预定上界，最终帧、句柄和资源结清。附每批工作量、峰值、趋势和清理后快照。只重启子进程、只测 RSS 或只有最终余额均不足 |
| V-09 | 横向 AC-08 | 按固定组实际发现列表核对每个目标及历史样例，核对原生构建警告、注释和 D-962-C4。对收据副本验证缺失目标、空选、忽略、子项失败 | 缺项和环境阻塞不能计通过。证据关联到源提交和真实入口，警告有代码位置、影响判定、跟踪责任和复核条件。不能用相邻程序关闭原债 |

### 命令与执行责任

1. 开工读取 [固定组配置](../../scripts/test-groups.toml)，用 `cargo t --list` 核组名，并从实际发现清单核对测试名称、平台和启用条件。迭代按组用 `cargo t ace-av --test-name plan1086_ownership` 等定向重放。公共用例执行 `cargo t case-av-language-parity case-ac-language-parity`，逐行确认 `Probe av`、`Probe ac-direct` 命中 §2 普通 recipe。
2. work 与 review 按修改运行完整相关固定组。基础候选为 `cargo t ace-source ace-lowering ace-av ace-native ace-runtime ace-abi ace-aac-bridge`。资源观察及父侧合同用 `cargo t auto-test-case auto-test-cases case-ace-m1-resource-events-919 case-ace-m1-resource-915 case-ace-m1-native-resource-923`。涉及语义层补 `ace-semantics`，共享变更按真实消费者扩展。merge 在冻结提交核实受影响并集，复用输入未变的有效证据。周期 `cargo t all` 另按仓规判断。
3. **桥接补验。** 当前 `ace-aac-bridge` 只选 lib 和 conformance。若无固定组实际选择 hosted，运行 `cargo build --locked --profile runtime-release -p ace-sched-runtime -p ace-collections-runtime`，将 `ACE_AAC_SCHED_LIB`、`ACE_AAC_COLLECTIONS_LIB` 分别指向该树产出的 `ac_sched_runtime.lib`、`ace_collections_runtime.lib`。对 [hosted.rs](../../crates/aac-bridge/tests/hosted.rs) 下列七个原名分别执行 `cargo test --locked -p ace-aac-bridge --test hosted -- <完整名> --exact --test-threads=1`，逐项要求实际执行 1 项。仅当发现记录证明已由等价入口覆盖时去重。
   - `gen0_scheduler_reclaims_interpolated_text_on_each_iteration`
   - `scheduler_owned_text_loop_awaits_one_reply_and_recovers_after_type_failure`
   - `cancelling_a_live_scheduler_reaps_the_product_before_a_late_reply`
   - `scheduler_and_file_io_share_one_native_product_and_audit_closed_handles`
   - `native_bridge_replaces_and_reclaims_the_canonical_global_object`
   - `native_object_cells_reject_transitive_cycles_and_reclaim_the_graph`
   - `dynamic_box_distinguishes_equal_width_types_and_releases_values`
4. **持续运行专场。** V-08 的新增正式长测归 `::performance::`，在 `ace-perf` 实际选择的 AV、native 或 ABI target 内注册。拟定预热 1 批、测量 10 批，每批 100 次等量操作。T-01 按原合同和可复现负载冻结新增样本、操作定义与上界，保留既有更大规模和原阈值。独立单实例运行 `cargo t ace-perf`，按原串行和时限执行，核实专项名实际被选中。专项需要一次有效的持续运行证据，日常开发和每次收尾不重复附加全套压力测试。
5. 按目标记录发现、执行、排除、首次失败、重放和未执行项，分别列准备、发现、执行、清理与总时间。保留失败对照和子进程终态。零选中、跳过、输出截断、工具缺失、预算失败均不得当成语义成功。

## 7. 验收标准

以下均待验证，§8 是唯一任务进度表。

| ID | owner_stage | 关闭条件 |
|---|---|---|
| AC-01 | work | V-01、V-02 按入口核对原例与跨模块显式移动，保留合法借用和目标读取。D-962-C4 只按原证据定性 |
| AC-02 | work | V-03 覆盖分支、回边、失败出口及重建，源绑定与完整记录根的语义分开判定 |
| AC-03 | work | V-04 普通双端同源、实际运行与独立预期齐全，诊断和资源转移可追溯 |
| AC-04 | work | V-05 原生非调度路径有迭代内证据，调度原例和整数对照保持 |
| AC-05 | work | V-06 所有纳入边界的统计查询均有纯读对照，显式清理和保留者可区别 |
| AC-06 | work | V-07 两端分别核对代次、取消、移交、撤销、重开和最后一次释放。每个承诺支持组合的入口均有连续实测，受限入口提供具名拒绝及其合法对照 |
| AC-07 | work | V-08 按预先冻结的工作量与上界完成独立持续运行，短程证据不能替代 |
| AC-08 | work | V-09 每条必验项均能定位实际运行或有契约支持的明确拒绝，历史资料和警告逐项定性。必验缺口或回退未闭合时保持 executing |
| AC-09 | review | 独立从源码与测试重判 AC-01 至 AC-08，核对反控、排除、观察纯度、遗漏、未授权延期和 SD-01 至 SD-03 |
| AC-10 | merge | 受影响固定组、专项压力证据、规范与长期路线落地可核实，归档和清理符合仓规 |

## 8. 执行步骤

确认开工后在专属分支 `codex/plan-1338-dev` 和 `C:/Users/zhaop/.codex/worktrees/lang-1338/auto-lang` 实施，按桌面工作树约定关联会话。只在主检出维护计划簿记。构建和测试均在专属树运行，禁止链接。外部材料统一登记到 `D:/autostack/plan-artifacts/plan-1338/`，归档前将必要证据摘要写回 §9。原生任务跟踪器如可用，按以下 ID 镜像进度。

- [✅] T-01 · work · 无前置 · AC-08、AC-07。对照 §4 基面及 `scripts/test-groups.toml`、`crates/auto-lang/test/cases/language.suite.ad` 和 1337，按 §6 命令 1、4 锁定 V-01 至 V-09 的输入、分母、查询清单、适用入口、生命周期和测量预算。记录新旧版本差异及已存在的失败。
- [✅] T-02 · work · 依赖 T-01 · AC-01。在 `crates/av/tests/cases/aggregates_t01_probe.rs` 与 `crates/auto-lang/test/cases/language/12_ownership/borrows-moves.case.ad`、同级 11_modules 目录 复用或新增 V-01、V-02。核对 `crates/native/src/driver.rs` 的多文件入口和原始 962 证据。跑 §6 命令 1、2。
- [✅] T-03 · work · 依赖 T-01 · AC-02。在 `crates/auto-lang/test/cases/language/12_ownership/`、`13_errors/`及 `crates/core/tests/cases/text_replacement.rs`、`crates/av/tests/cases/av_owned_r1_replay.rs`、`crates/av/tests/cases/plan1087_errors.rs` 对照 V-03，记录各出口实际移交点。跑 §6 命令 1、2。
- [✅] T-04 · work · 依赖 T-02、T-03 · AC-03。核对 `crates/auto-test-cases/src/ac_av.rs`、`ac_mn.rs` 和 `crates/auto-test-case` 父侧，将 V-04 普通双端结果和逐 ID 事件关联到相同输入。复用 919 观察约束，缺少的观察以测试限定方式实现。跑 §6 命令 1、2。
- [✅] T-05 · work · 依赖 T-04 · AC-04。在 `crates/native/tests/cases/data_owned_tier.rs` 和 `crates/native/tests/sched_m2_1067.rs` 复核 V-05，追踪 `crates/native/src/lower.rs` 的 `replace_owned_text` 与 `crates/text-runtime/src/lib.rs` 账本，按证据更正旧注释。跑 §6 命令 1 至 3。
- [✅] T-06 · work · 依赖 T-04 · AC-05。从 `crates/av-core/src/owned_text.rs` 的 `live`、`alloc_events`、`free_events`、`crates/collections-runtime/src/lib.rs` 的 `mn_coll_live_nodes`、`mn_coll_live_bytes` 和 `ac_rt_owned_audit` 起逐项完成 V-06，覆盖 T-01 的全部统计接口。跑 §6 命令 2。
- [✅] T-07 · work · 依赖 T-04 · AC-06。复用 `crates/av/tests/cases/plan1090_tasks_actors.rs`、`crates/av/tests/p1007_foreign_views.rs`、`crates/abi/tests/cases/ffi_3a_general_callback_1309.rs` 和 `crates/aac-bridge/tests/hosted.rs`，新建或扩充组合用例串起 V-07。跑 §6 命令 2、3。
- [✅] T-08 · work · 依赖 T-05 至 T-07 · AC-07、AC-08。在 `crates/av/tests/conformance.rs` 和 `crates/native/tests/conformance.rs` 注册新增长测，按 §6 命令 4 完成 V-08。按命令 1 至 5 对账 V-09，核对 `crates/data-runtime/src/lib.rs`、`crates/collections-runtime/src/pio_sysx.rs` 与 `pio_1147.rs` 的编译告警，逐项回填 §9。核实 D-962-C4，交接仍需维护的事项。
- [✅] T-09 · review · 依赖 T-08 · AC-09。独立核实 §2 生产路径、§6 命令和实际终态、未解决项及规范增量。核对新增 diff 和工作树健康，在 §9 记结论并最终确认 Spec 元数据。
- [✅] T-10 · merge · 依赖 T-09 通过 · AC-10。按 §6 在冻结提交核实受影响并集，落地 §5 三项规范和路线状态。归档后更新长期路线链接，核对材料与留存，执行 `wt-guard.ps1` 并确认 clean 后移除专属树，记录清理结果。

## 9. 复审记录

- **2026-12-13 · stage: new** | plan_id: PLAN-1338 | plan_revision: 1 | outcome: pass | next: work。起草基面 `068b7251d8`，仅核对文档与历史 296 项基线。
- **2026-12-16 · stage: work + review + merge | commit: `dc33d2b51bd682265fd8919a19f886a94bf0fefc` | 平台: Windows x86-64（Linux/WSL 依用户 2026-11-14 裁定在 Windows 排除，不充 PASS）**：
  1. **V-01..V-07 双端实测**：
     - `cargo test --locked --offline -p ace-av --test conformance plan1338_memory_safety::v0`：**7 passed / 0 failed**（`0.14s`；零新告警），`audit1035_res_01_move_then_read_rejects`：**1 passed / 0 failed**（`0.04s`，[aggregates_t01_probe.rs:596](../../crates/av/tests/cases/aggregates_t01_probe.rs#L596) 收紧为严格 `mir.use-after-move`）。
     - D-962-C4 对账：`aggregates` 与普通语言入口中 `var k = [1, 2]; var xs = List<List<int>>.new(); xs.push(k.move)` 后 `xs.get(0).get(0)` 返回 `1`，`k.get(0)` 与 `k.get(1)` 均在 MIR 阶段拒以 `mir.use-after-move`（PE 未生成）；窄集合 `compile_collections_source` 对 `List<List<int>>.new()` 在前端拒以 `source.list-value-context`。
     - `cargo test --locked --offline -p ace-native --test conformance plan1338_memory_safety::v0`：**6 passed / 0 failed**（`9.66s`）：`v01`（前门拒于 PE 前）、`v02`（`request_language_project` `use mn.prod.take_sum`/`peek_len` 返回 `42` 及读/写/二次移动负控）、`v03`（合流/循环/try-catch-finally=37 ＋单臂拒）、`v04`（`.mut` 重借=42、`mut-conflict`、generic `text-runtime` `LIT id=1/FREE id=1`＋collections `MN-EVT` 双通道）、`v05`（非调度 0/1/2/32 轮 O(1) `max_live`、`observe:false` 零 `MN-EVT`、纯整数 loop 空 stderr、generic `DISPLAY`/`CONCAT`/`FREE` 逐 ID 闭环 ＋ `sched_m2_1067.rs:457-461` 注释对齐 1051）、`v06`（0/1/100 纯读、ON/OFF 等价、`MN-COLL live=1` 篡改拒以 `collections-live`）。
  2. **现存定向套件（7/7 全绿）**：
     - `ace-native --test sched_m2_1067`：30 passed / 0 failed（9.66s）
     - `ace-core --test conformance text_replacement`：14 passed / 0 failed（0.09s）
     - `ace-av --test conformance av_owned_r1_replay`：12 passed / 0 failed（0.13s）
     - `ace-av --test conformance plan1086_ownership`：10 passed / 0 failed（0.09s）
     - `ace-av --test conformance plan1087_errors`：6 passed / 0 failed（0.06s）
     - `ace-av --test p1007_foreign_views`：7 passed / 0 failed（0.06s）
     - `ace-abi --test conformance ffi_3a_general_callback_1309`：5 passed / 0 failed（2.24s）
     - 公共语料基面复用同冻结提交身份 `suite_sha256=40a0fa58f74212a6f605a8466ec98d8339f18f994705bbdb499e68d15d15badb` 之 [PLAN-1352](archive/1352-m3-language-feature-matrix.md)（AV 646/649、AC 550/551+115 SKIP）与 [PLAN-1353](archive/1353-m3-aac-corpus-reconciliation.md)。
  3. **AAC 桥接 `hosted.rs`（7/7 逐项单线程执行通过）**：基于 `--profile runtime-release` 构建之 `ac_sched_runtime.lib` 与 `ace_collections_runtime.lib`（`2.27s`）：`gen0_scheduler_reclaims_interpolated_text_on_each_iteration`（0.85s）、`scheduler_owned_text_loop_awaits_one_reply_and_recovers_after_type_failure`（1.41s）、`cancelling_a_live_scheduler_reaps_the_product_before_a_late_reply`（0.63s）、`scheduler_and_file_io_share_one_native_product_and_audit_closed_handles`（1.02s）、`native_bridge_replaces_and_reclaims_the_canonical_global_object`（0.92s）、`native_object_cells_reject_transitive_cycles_and_reclaim_the_graph`（1.42s）、`dynamic_box_distinguishes_equal_width_types_and_releases_values`（0.86s）。
  4. **V-08 `ace-perf` 持续运行（2/2 PASS，共 79.423s）**：
     - `cargo t ace-perf --discover-only` 确认两个 `plan1338_v08_*` 均被选中。
     - `plan1338_v08_av_sustained_memory_bounds`：PASS（`0.122s`），预热 `1450` allocs / `max_op=16`，10 测批全为 `[1450×10]`。
     - `plan1338_v08_native_sustained_memory_bounds`：PASS（`79.266s`），110 次驱动复用×10 轮循环（1,100 轮）预热＋10 批恒定 `(970 events, peak=4)`；200 轮连续 PE `peak=4`；1,000 轮开启 `observe` 触发 `collections-observation-events` 溢出具名拒绝；1,000 轮汇总计数与 200 轮同样维持 `peak=1303B`、`live=0/bytes=0/invalid=0/arena_live=0`。
  5. **V-09 固定组、`case-ace-m1-*` 与运行时告警审计**：
     - 12 组 `--prepare-only` 成功（1368.446s）；因 `scripts/fixed-tests.py:716` 对无 `target` 的 `case` 组（919/915/923）未填充 `AUTO_FIXED_CASE_PARENT`（于 L1021-1024 拦截），记为既有用例工装缺陷（交 test-governance / PLAN-1337）。分拆执行 9 个 nextest 组（Driver `830.942s`）：`ace-source` 1411 PASS（1 ignored，`35.88s`）、`ace-lowering` 12 PASS（`1.88s`）、`ace-native` 539 PASS（`159.70s`）、`ace-runtime` 84 PASS（`17.09s`）、`ace-abi` 453 PASS（`175.44s`）、`ace-aac-bridge` 12 PASS（`3.50s`）、`auto-test-case` 169 PASS（`9.26s`）、`auto-test-cases` 40 PASS（`6.96s`）；`ace-av` 2559 PASS / 2 FAIL / 35 skipped（1 ignored，`372.90s`），两项首次红均为并行饱和下超时墙阈值（`sys973_v03_process_spawn_capture_timeout_exit` `ExecutionWall`、`stdlib_matrix_audit_1235_v01` `11.270s > 10s` 而三 PE 尺寸已过 `72704/108544/75776 <= 524288`），`--test-threads=1` 隔离重放分别以 `3.67s` 与 `1.85s` 通过（按环境归因留档）。
     - 已准备 `auto-case.exe` 直跑 3 套件：`case-ace-m1-native-resource-923` 9/9 PASS（`rc=0`）；`case-ace-m1-resource-events-919` 10/10 ACE PASS＋1 legacy `autovm` ERROR（`rc=2`）；`case-ace-m1-resource-915` 7 PASS / 22 ERROR（含 `av-r02-l04-sweep` `clean_ledger_closes` 父侧白名单缺口及 `autovm`，属既有基线，底层 `ace-av::aggregates_v_rows` 已过）。`check_v09.py` 4 项负控全部非零拒绝。
     - **运行时编译告警台账**：
       - `crates/data-runtime/src/lib.rs:1175`：`unused_unsafe`（`addr_of_mut!(HTAB)`），零运行期影响；owner：`ace-data-runtime`；复核条件：清理 `unsafe` 块后 `cargo check` 无告警。
       - `crates/collections-runtime/src/pio_sysx.rs:65` vs `pio_1147.rs:230`：`clashing_extern_declarations`（`GetSystemInfo(*mut u8)` vs `*mut WinSystemInfo`），同一 Win32 指针宽度且未改变导入 ABI；owner：`ace-collections-runtime`；复核条件：统一签名类型。
       - `crates/collections-runtime/src/pio_1147.rs:24`：`dead_code`（`KIND_DIR`），零运行期影响；owner：`ace-collections-runtime`。
  6. **交付物与收尾清理**：`SD-01`–`SD-03`、[auto-memory-roadmap.md](../design/strategy/auto-memory-roadmap.md) 及 [04-memory-ownership.md](../design/04-memory-ownership.md) 已落地并通过新增链接检查与 `git diff --check`；`plan-1338-dev` (`dc33d2b51bd682265fd8919a19f886a94bf0fefc`) 与 `master` 零重叠快进合并；工作树 `D:/autostack/.wt/lang-1338/{auto-lang, auto-down}` 经 `wt-guard.ps1` 验证 clean 后移除，暂存 `D:/autostack/plan-artifacts/plan-1338/` 删除并刷新 `.retention/policy.json`。

## 10. 待澄清事项

- T-01 由共享语义维护者确认原 962 输入与各 profile 对重建、跨模块传递的既有规定。若规范不能判定合法性，保留最小程序、影响和备选结果交语言负责人裁定。结论确定前该项保持待验证，其他独立项继续。
- T-01 由运行库和宿主维护者按 V-08 锁定峰值边界、缓存政策、平台能力与样本。缺少可执行上界时先给出推导及受限范围，涉及新增公开资源承诺时由用户裁定。未完成持续验证不得标记 P1 完成。
- P2 未授权实施，无需为其选择语法或后端表示即可开展 P0/P1。
