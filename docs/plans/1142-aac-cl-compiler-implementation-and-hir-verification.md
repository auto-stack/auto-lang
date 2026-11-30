---
plan_id: PLAN-1142
status: executing
feature_name: AAC CL 编译能力补齐与 HIR 验证收口
author: [Codex]
created_at: 2026-11-26
updated_at: 2026-11-29
plan_revision: 6
current_step: 4
total_steps: 12
depends_on: [PLAN-1050, PLAN-1054, PLAN-1141]
supersedes_spec_components: [docs/specs/auto-ac/aac-complete-semantics.md, docs/specs/auto-ac/aac-instantiation-and-cte.md, docs/specs/auto-ac/aac-certification.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [auto-ac, ace]
---

# [PLAN-1142] AAC CL 编译能力补齐与 HIR 验证收口

## 0. 变更摘要

r2 将原分立的编译实现和 HIR 复验草案合并。1054/T-14 剩余源语义、HIR/MIR 与 native 修复，以及 1054/T-10 HIR 规模债务统一在 AAC 编译实现中分批验收。1141 提供逐项基线和测试入口，1143 接最终 Windows x64 三代认证。

### 2026-11-28 r5 · 按用户委托裁定 T-03、语言批次与原生 cell 范围

1. **桥构建预算（D-1142-01）归 T-03。** 同意对受影响的 AAC 原生对象生成车道按有界 ABC 体量分档，小输入保持 5 s。先用桥自身的阶段计时校准档线和生产硬上限，记录解码/验证、lowering/COFF、链接与执行时间。生产规则以已验帧的实际 ABC 长度为输入，父进程和执行器共享公式并受调用者剩余总期限约束。保留现有取消、清理及输入/输出限制，link driver、CT 和 hosted 的预算各沿原合同。验证小档、边界大档、短外层期限、取消与超限清理。以正式配置让同一 dense-1x 的 ABC 链成真实 PE，独立 AV 复核退出值。对现存替代源码独立求值：三次 `a=b`、8497 次 `a=a+b`，`b=2`，预期 16996，与临时测量的 PE 值相符。AV 实跑及正式配置验证仍待交。
2. **解析器表规模（D-1142-02）归 T-03。** 先用 119,052 B / 17,005 行样本核首个触发的 sentinel 及活用/累计高水位。`saves/hints/pvals/pops/optriv` 等已经分页，`fr` 仍是平表。优先复用或回收存储，对实际仍受平表限制的表做窄范围分页，已分页表的旧阈值以包含这些表的总量预算及有界检查承接。保留每个 A2X List 的 65,536 元素合同、语义深度、步数和总内存上限。2× 要实际进入语义并产出经独立回读的 ABC，4× 保留规模测量或具名受限结果。保留原样不可恢复的证据限制，复跑全树单包及 1050 MIR。
3. **T-06–T-09 按逐行根因分工。** 1142 直接补 AAC 闭包捕获和调用、泛型/trait/spec、通用 CTE/标注、效果/异步的源码语义与 lowering、FFI 的声明和调用接线。按原 target 合同选真实 C/Rust/Python provider 取证。运行时、ABI 或 provider 本身的缺口按对应生产 owner 交接并回验，直接 AC 的用例与证据同步给 1144。1068 继续负责已认领的 std 模块、平台待办、全树 project 与最终矩阵。对 205 行以 Case/check、首个失败阶段和具体实现定位分配一个主责，重跑后更新判定；分项交付到位即可接续。
4. **文本和 List 模块 cell（D-1142-12）留在 T-04/T-05。** 端到端接 initializer、类型化 MIR/ABC、worker/bridge 准入和原生存储。验证初始化一次、覆盖/释放、借用、类型不匹配和初始化失败，原样 Gen1 及独立 oracle 双验。通用对象/映射字面量转专项后继，先逐行区分已可归正常 record/类型化容器的修复与真正的对象/Map 语义缺口，复用既有 AV/AC 合同。移交的 required 行仍纳入 1143 的完整验收，专项具名交付后回验。本条仅确定立项边界，编号另行分配。

### 2026-11-29 r6 · 按用户委托裁定 cell 验收与负向诊断

1. **T-04 保持进行中，T-05 可以继续。** 两项按各自证据验收。T-04 的 List 整体赋值和复合下标写、无控制台效果的文本 cell、初始化除零路由与释放证据继续由 1142 收口，保留在 D-1142-12。除零须按原 oracle 在真实 Gen1 PE 上观察到运行期陷阱。T-04 须补齐 r5 的五项 cell 验证后才能标记完成。T-05 的三个嵌套函数 PE 探针已由实施侧报告通过，先跑原样矩阵及受影响固定组，记录逐行差异和已有红项，再提交本批。
2. **释放须有原生运行时证据。** 优先复用 PLAN-919 的 collections 资源事件及解码器。以 Gen1 编译链接的真实 PE 运行模块 cell 覆盖用例，在程序仍运行时确认被替换的 owned 资源在应释放处恰好释放一次，并断言新值可读。对已分配资源后失败的初始化，按运行时契约验证回收和无重复释放。若现有观测缺少 cell 接线，只补必要的测试接线或测试探针，默认执行的 ABI 与输出保持原合同。进程退出后的操作系统回收不计作释放证据。
3. **负向诊断保持原 AutoDown oracle 和判分合同。** 阶段、诊断码及用例要求的消息均须匹配。AAC 仍输出不同诊断码或缺少所需消息的行保留 FAIL。先核实缺参、重复参数等拒绝条件，再在诊断生产端按已确认的公开语义输出规范码和消息。禁止在 Gen1 判分器加码名映射。用 `av.parity.1080.missing-call-argument` 对照相邻负例验证，避免把整个 `bind.arguments` 族一并归为 `source.argument`。

## 1. 目标

以 [1141](archive/1141-aac-cl-corpus-oracles-and-replay.md) 冻结的原样 AutoDown 检查和 1068 的正式或在途证据为输入，完成 AAC 所属的实现缺口，使 required 语言行为与规范预期诊断能通过实际 Gen1 编译和执行验收。恢复并复验原大输入在原预算下产出可独立验证的 ABC，并回归全树 S 单包及 1050 MIR。

## 2. 架构方案

- 源语义使用 `experimental/ace/aac/semantics/{declarations,binding,typecheck,foreign_contract,foreign_json}.at`，接现有 1048/1050 实例化及 CTE。
- HIR/MIR 复用 `experimental/ace/aac/hir/core_hir.at` 和 `experimental/ace/aac/mir/{lower_base,verify_base,base_abc}.at`，保留稳定 ABI 与已有指令。宿主、后端与外部调用沿 `experimental/ace/crates/aac-bridge/src/execution.rs` 和实际 provider 接缝。
- 规模验证关注 `build_views`、`verify_binary`、`verify_call`、`verify_blocks` 和 `has_budget`，复用 1054 的制备及 gen-next、独立 ABC 验证和 `experimental/ace/tests/aac-syntax/tests/aac1050_mir.rs`。

## 3. 技术栈

Windows x64 MSVC，AAC Auto 主体，仓内 Rust 测试和机器后端。统一使用实施专树 `D:/autostack/.wt/lang-1142/auto-lang`、`plan-1142-dev` 和材料目录 `D:/autostack/plan-artifacts/plan-1142/`。执行各批用例时保持原适用条件和资源上限，具名长测串行。

## 4. 需求分析与背景调查

2026-11-26 用户要求核查 1054 遗留并将后继合并为约三个计划。本轮更新仓内计划和跟踪文档。实现时按 1141 的逐项清单复现。1068 已有列表索引、标量 Option fallback、文本插值、记录构造、宽整数、部分所有权、空捕获闭包、显式实例和 `#in sys is current` 标准库构建工作，逐项核其有效范围和源码身份。1068 保留已认领的生产任务及 M2 三端验收。共享修复按实际阶段确定唯一实施责任人。

T-10 的历史 dense 输入为 59,546 B、8,505 行，曾在 HIR 验证阶段确定性遇到 `resource.semantic`。现已存在按 args、exprs、blocks、statements 查表的索引，其中 `verify_binary` 使用实参区间，`verify_call` 和 `verify_blocks` 消费 views。全树自编译已经有 1054 的证据，原 dense 样本、既有预算和验证长尾仍须专项对账。按归档生成方式、保存的生成器、摘要或可证来源恢复输入。若原件身份无法确认，具名保留证据缺口并注明独立同形样本的差异。

依据 [1054 归档](archive/1054-aac-generations-and-independent-certification.md)、[债务登记](KNOWN-DEBT-AND-RISKS.md)、[1068 现行任务](1068-ace-m2b-three-backend-parity-and-aac-proof.md)、[AAC 语义](../specs/auto-ac/aac-complete-semantics.md) 和 [AAC 实例化与 CTE](../specs/auto-ac/aac-instantiation-and-cte.md)。

## 5. 详细设计

### HIR 规模

- 分别记语法、HIR 回读、MIR 验证、ABC 编码的预算、输入输出与工作计数。用同形 1×/2×/4× 样本和同规模无效输入定位长尾。原配额用于对照。桥预算校准与解析表存储按 §0 r5 的范围实施，保留其他相关资源合同。
- 若实测仍有残差，在实际访问时计费并复用现有索引，保持源顺序、首个诊断、稀疏或重复 ID 的拒绝行为及有界分配。原样通过且无残余时，以落地复验证据关闭 T-10。
- 独立回读 ABC。核重复/悬空引用、属主错位、类型错配、未初始化、借用及真实资源耗尽。

### 语言实现

- **值、控制流与所有权**。覆盖 1080、1082、1083、1085、1086、1122 所属的剩余行。处理 pipe `.field`/binop、数组字面量/切片/下标、守卫匹配及整数分支、非标量全局初始化、reborrow、所有权转移、`?T`、`!T`、有符号宽度和浮点。保留单次求值、短路、初始化顺序、生命周期及错误传播。按实际根因分派 `legacy.*`。
- **闭包、泛型与编译期**。覆盖 1081、1088–1092 及 `pending_templates=1`、`pending_compile_time=2` 对应的剩余行。处理捕获、间接调用、模板形参、递归/跨模块实例、trait/spec，补 `#if/#is/#for/#macro` 与命名空间 `in`/`#in`、标注/元数据组合。维持实例身份、遮蔽、捕获生命周期、CT 依赖和资源边界。使用既有机器后端和 CT 服务，源码语义由 AAC 的 Auto 主体完成。
- **效果与异步**。覆盖 `pending_effects=3` 及关联组合，接 1067 的异步合同。补 `try/catch/finally` 的跨调用错误边及清理，补 `await/yield/task/go/reply` 的挂起、恢复、取消、错误传播和作用域行为。
- **FFI**。覆盖 `pending_foreign=4`，按现有 target 合同处理 `use.rs/c/py` 的声明、类型布局、许可、绑定与调用。区分 AAC 源语义/lowering、现 AC 执行期、实际 provider 和语料适用条件。对原准入的调用实测真实库和符号，对预期拒绝保留阶段码，维持自举编译器导入合同。
- **联合验收**。每批在同一个树上保留真实 Gen1/PE、独立 AV oracle、阶段诊断及坏输入证据。使用原样 AutoDown 用例。对 1068 的 AV/AC/A2R 交接提供同源及适用后端证据。效果/FFI 与前面批次的结果值、资源、闭包和 CT 接缝在同树完成组合检查。

### 规范增量

| delta_id | 操作 | 目标 | 合同变化与依据 | 验收 |
|---|---|---|---|---|
| SD-01 | 按实测修订 | `docs/specs/auto-ac/aac-complete-semantics.md` | 已验的值、控制、资源、效果、异步与 FFI 宿主边界。 | AC-02/04/05 |
| SD-02 | 按实测修订 | `docs/specs/auto-ac/aac-instantiation-and-cte.md` | 闭包与实例化、CT 行为及资源边界。 | AC-03/05 |
| SD-03 | 视合同变化修订 | `docs/specs/auto-ac/aac-certification.md` | 原规模输入与预算能力边界。实现内部优化记复验收据与债务。正式认证状态由 1143 落地。 | AC-01/05 |

## 6. 测试设计

各批先复用当前冻结结果，修改后运行相应原样用例与定向正负控，最终在同一提交按实际触面选固定组并集。

| ID | 计划验证 |
|---|---|
| V-01 | 用 1141 清单逐项对账首个失败环节、适用条件、原 oracle 和生产 owner。核 1068 已交与在途范围。 |
| V-02 | 以原样 V-G1b dense 和 V-G1d S 全树 gen-next 单包产出独立解码和验证的 ABC。对比 1×/2×/4× 计数与原预算、错引用/属主/未初始化/小预算等反控，跑 `cargo t ace-aac-syntax ace-aac-gen1`，保留全部 1050 MIR 回归。若无法恢复原样身份，记录可复验的替代样本及仍缺的证据。 |
| V-03 | 复验值、控制流、所有权和数值族，覆盖单次求值、短路、越界、guard 不匹配、初始化依赖/环、重复移动、越权借用、宽度溢出、浮点舍入和错误传播。 |
| V-04 | 独立对照捕获副作用与资源寿命、递归及跨模块实例、实例去重、约束和 CT 分支、错误/预算。核实际 CT 服务回执、独立 HIR/MIR/ABC 回读和同源重复构建。 |
| V-05 | 真实运行效果与异步语料并与独立 AV 对照，验证跨调用异常、清理、取消和恢复。 |
| V-06 | 按原 target 用真实 C/Rust/Python provider 跑正反例，核权限、ABI、符号、原生/自举导入边界和组合行为。 |
| V-07 | 运行 `cargo t ace-aac-syntax ace-aac-gen1 ace-aac-bridge case-aac-gen1-language-parity` 和实际受影响的 `ace-native` / provider 组。按用例交 Windows x64 PE、原 oracle、作用域和诊断等逐项证据，向 1068 交适用三端证据。 |

## 7. 验收标准

| ID | owner_stage | 结果 |
|---|---|---|
| AC-01 | work | **partial（2026-11-28 更新：dense-1x 与 dense-2x 均已产出独立回读的 ABC 并跑出真实 PE，见 T-03；4× 仍受解析器步数上限限制，原件身份缺口不变）**：原件身份未核实 → 交付独立同形样本并记形状差异（单函数 8,500 语句，与真实「按函数切分」形状不同），HIR 规模债务继续开放（D-1142-01/02/04）。已实证：dense-1x 产出 1,020,070 B ABC（18–23 s）；全树 S 单包 `gen-next` 通过（ABC 617,789 B / 151 COFF / 子代 exe / 退出 0）；`aac1050_mir` 串行 66/66。dense ABC 已在临时预算下链成 PE，源码预期与实测退出值同为 16996。正式桥预算、独立 AV 回放和 2× 入语义并产出 ABC 仍待按 §0 r5 验收。V-02。 |
| AC-02 | work | **partial（2026-11-26）**：控制台 `print` 面 int/char/文本/f32/f64 已源码到真实 PE（字节与退出码正确），矩阵 34→36 PASS、0 回归；T-05 批次另放行一行式 option 分支、`x.view`（非文本车道）与 `x.mut`，借用族 20 行前进且零回归。值/控制其余形状（数组字面量、复合赋值、记录字段写、方法体 `.` 接收者、脚本顶层全局、owned text 借用）与 bool 打印仍为具名缺口（D-1142-03/06/07）。V-01/03/07。 |
| AC-03 | work | 模板、闭包、泛型和 CT required 行及错误反控通过，实例与编译产物可重放。V-01/04/07。 |
| AC-04 | work | 效果、异步和 FFI required 行通过原契约，实际 provider、异常资源边、组合行为和自举工具导入可复验。V-01/05/06/07。 |
| AC-05 | review | 复核全部实证、仍缺的证据、原适用条件、受影响回归与规范增量。 |
| AC-06 | merge | 核落地身份与据实关闭的 HIR 债务，向 1143 交付语料收据和冻结输入。 |

## 8. 执行步骤

实施开始时在可用任务面板登记下列任务 ID。

- [x] T-01 锁定用例与范围
  - owner_stage: work。对账 1141、1068/T-11–T-17 和历史 1054 缺口，区分已交、在途 owner 和本包工作。核原样证据、适用条件和 FFI 接缝。V-01。
  - ✅ 2026-11-26（`a5eb5836f` 基面重放）：复现 1141 冻结台账——617 行 / 599 required / 34 PASS / 78 FAIL / 487 named_gap / 17 declared_skip / 1 no_pair / **0 adapter_error**（`prep/gen1-r1`，suite SHA-256 `78c26d5e…`，与本计划基线一致）。逐行归因（`tools/explain_gaps.py`，按 `ERROR <code> <sid> <lo>..<hi>` 跨度回读源码）得：`bind.unresolved` 99 行中 **71 行为控制台 `print`**，其余为 `fail` 6、`assert*` 4、1124 嫁接名 4、`__ace_text_find` 1、闭包捕获 9；`aac.pending-work/1` 205 行 = effects 92 / foreign 55 / templates 32 / compile-time 26（与 1068 T-16 在途面重叠部分按 1068 现行合同保留）；`hir.unsupported` 35 行集中于数组字面量、复合赋值、记录字段写、方法体 `.` 接收者与嵌套函数。据此分派：`print` 归 T-04 值/控制面先行，其余按批次。
- [x] T-02 恢复 dense 与全树验证输入
  - owner_stage: work。核 V-G1b/V-G1d 的原输入与生成身份，以原配额复跑，保存阶段计数和首次故障。V-02。
  - ✅ 2026-11-26：**原件身份缺口具名保留**——1054 材料区按 merge 全删裁定已删除，V-G1b 原 59,546 B / 8,505 行样本及其生成器均不可恢复，无法逐字节复原。按本计划 §5 交付**独立同形样本** `plan-artifacts/plan-1142/samples/dense-1x.at`（59,546 B / 8,505 行 / CRLF，生成器 `tools/gen_dense.py`，SHA-256 `eae25b44…`），其**形状差异**为「单函数 8,500 条赋值语句」，与历史样本（成本落在 2^25 工作预算内）不同：本样本当前需 5–10×10^9 工作单位与 >4M 语义步，故不能以「同预算」声称等价。2x/4x 样本为同形状 17,005 / 34,005 行（119,052 / 238,052 B）。首次故障链与阶段计数见 T-03 记录。
- [~] T-03 复验并收口 HIR 规模债务
  - owner_stage: work。前置 T-02。量化现有 views，定位残差并按需要修复。核原样 dense、全树 S 单包与 1050 MIR 回归。V-02。
  - ◐ 2026-11-26（`d2a5fb862`）：实测三堵墙并修掉前两堵。(1) **编译侧自记账预算**：`gen1-worker` 固定 `A2X_RT_BUDGET=1<<25`、语义步数取驱动默认 `1<<20`，59,546 B 样本分别在 0.2 s 与 22 s 以 `trap:Budget` / `ERROR resource.semantic` 拒绝——按「与准入规模线性」的具名公式改为 `max(1<<25, bytes*1<<17)` 与 `max(1e6, bytes*512)`（实测需求 ~1,024–2,048 步/行）；日间 15 s 单例墙钟上限保持默认，测量入口可用 `AAC_GEN1_BUDGET_MAX_MS` 显式放宽（默认不变）。(2) **ABC 产出**：修正后 dense-1x 在 18–23 s 产出 **1,020,070 B** ABC（历史原样本记 1,062,700 B），`write_stage_report` 报 `MIR aac.base-mir/1`。(3) **残余两墙（具名，未闭）**：`aac1053-bridge` 的 `BUILD_BUDGET=5s` 对该 ABC 的 COFF 产出不足（`bridge.deadline`，4.99 s 处终止，cleanup completed）；2x（119 KB / 17,005 行）在自举前端 `resource.source` 准入即拒（`semantic_driver.at` 单页 60,000 上限与 64 MiB 总量外的分页准入），未进入语义阶段。1050 MIR 回归已在本轮串行车道跑通（66/66，见下）；全树 S 单包（`gen-next`）结果见下条。
  - ◐ 2026-11-28（`3c0186cb6`）：**dense-1x 的「超限」主因是编译器回归，不是规模墙**。用保留的历史准备件二分（`gen1-res33` 15 s 通过 / `gen1-res34` 起超限）定位到 `4aa6e8ab7`：`enum_value` 对每个已解析为局部/字段的 postfix 表达式都按名字扫全源（O(n²)）。修后 dense-1x 编译 **13 s**（原公式预算 7.8e9 内），ABC 1,020,070 B 不变。**dense ABC 第一次跑出真实 PE**：把 `BUILD_BUDGET` 临时放宽到 60 s（仅测量）后，整条链在 worker 预算 17 s 内 exit **16996**（链总 19–20 s；ABC SHA-256 前缀 `941bdfa5…`）。冻结 5 s 下桥仍在 4.9997 s 处 `bridge.deadline`（D-1142-01）；2x 样本仍在自举解析器虚拟机的表容量处 `resource.source`（帧/提示 50,000、值/操作数/操作符栈 60,000，D-1142-02）。两堵墙都是冻结合同的取舍，**待用户裁定**。验证（`prep/gen1-res50`、`prep/native-b12{,-semantic}`）：矩阵 `cl-res35` 89 PASS / 76 FAIL / 434 named_gap / 0 adapter_error（wall 147.81 s，receipt `670e9cc5…`、rows `efca8c6d…`）；`ace-aac-syntax` 53/53、`ace-aac-gen1` PASS、`ace-aac-bridge` PASS；`aac1050_mir` 串行 66/66（43.27 s）。
  - ◐ 2026-11-28（r5 裁定执行；`c929677c8`、`ea8d0c2f0`、`fb6f94cd7`、`5a4852ae0`）：**2× 样本（119,052 B / 17,005 行）已产出可独立回读的 ABC 并跑出真实 PE**。逐环实测与修复：(1) **桥预算分档**（`c929677c8`、`5a4852ae0`）——桥内分步计时：解码与 AV 准入合计 <20 ms，时间全在原生代码生成且约按 n^1.8 增长（ABC 240 KB 1.7 s、510 KB 5.8 s、1,020 KB 19.7 s）。`Mode::build_budget(abc_bytes)`：≤300 KB 保持冻结的 5 s，其后 15 s / 48 s / 硬上限 150 s（各留约 2.5× 实测），只作用于 `NativeObjects`/`NativeCollections` 的对象生成；父进程墙钟（按帧内 ABC 长度）与执行器预算共用该规则并受调用方剩余期限约束；link driver、CT、hosted 预算不变。单元测试 `build_budget_follows_the_abc_size_tiers`。(2) **解析器准入**（`ea8d0c2f0`）——首个触发的是解析器机器的工作字节估算（1,073,839,672 > 1 GiB），其中边表 `ef` 2.64 亿元素占 1,057 MB；帧栈 520、`saves` 115、`pvals`/`pops` 各 2/6、`hints`/`optriv` 0、深度 12——平表容量均未触及。根因是边竞技场的二次方重定位：父帧孩子段一旦被后续分配「超越」，每加一个孩子就把全部已有兄弟搬到前沿（约 n²/2，17,005 条语句 = 1.32 亿）。改为在 40 槽帧的空槽 36 记录段预留末端：段内有余量原地写，写满时仍在前沿的帧原地扩容、被超越的才搬迁，预留按几何倍数。A2X 单 List 65,536 合同与深度、步数、总内存上限均未改动，未新增分页。dense-1x 的 ABC 逐字节不变。(3) **单函数准入**（`fb6f94cd7`）——2× 随后被 ABC 编码器的单函数守卫（槽数+块数+指令数 ≤ 65,536）拒绝：实测 1× 为 25,499 槽 / 33,999 指令，2× 为 51,005 / 68,005，即每条 `a=a+b` 占 3 个临时槽 + 4 条指令。按裁定回收可复用槽位：标量临时槽在语句边界归还、同通道的下一条语句复用（借用临时与 owned 车道不复用）；标量读取像记录一样直接用局部槽，不再先 COPY。V-02 的「未初始化读取」负控原以第一条 COPY 构造，现改为让 return 块读一个只在别的块里定义的临时槽，仍被 `mir.uninitialized` 拒绝。- **过程中被验证网拦下的错误**：首版空闲表只把最后一项复制过来、没有把被取出项挪走，同一槽在一个语句里被发出两次——矩阵 89→87（`av.parity.1079.mixed-width-explicit` 得 6 而非 42、`av.parity.1083.wildcard-arm` 得 `red/other/red`）、语料扫描 1 失败、`aac1050_mir` 65/66。改为真正的双向交换后全部恢复，未合入过错误版本。- **结果**（`prep/gen1-res60`）：dense-1x ABC 1,020,070 → **510,125 B**（SHA-256 `1e441acd85639565e174bf555075b0e16ec26d7999ac8a85740644a3f5191cb0`），独立 AV 回读 **16996**，真实 PE exit **16996**；dense-2x ABC **1,020,230 B**（SHA-256 `4e5c2a7df1660628913940f565dec8007376c2ca8541de8f81f4a1666de89bd2`，1 函数 1 块），独立 AV 回读 **34001**，真实 PE exit **34001**。两个期望值均由样本源码独立算出（1×：三次 `a=b` 后 8,497 次加 2；2×：`a=a+b` 17,000 次）。回读工具 `tests/aac-gen1/src/bin/abc-av-run.rs`（解码 → AV 校验 → 拆单元 → 链接 → AV 解释执行，`ABC_AV_RUN_DUMP=1` 可打印入口函数 MIR）。- **验证**：矩阵 `cl-res39` **89 PASS** / 76 FAIL / 434 named_gap / 17 skip / 1 no_pair / **0 adapter_error**（wall 169.81 s，receipt SHA-256 `89e90ece701814123f4626574666394ef925f49fb0dc0a63656ef55ab94d59a2`、rows `3feb3bbc77142186526e0362bae187a69c0fbbf20376cea5d90878314eb9d01`）；`aac1050_mir` 串行 **66/66**；`ace-aac-bridge` PASS（lib 3/3 + conformance 7/7）；`ace-aac-gen1` 组内 `gen1_corpus_sweep_ac_native_probes` 10.96 s 超其 10 s 门，单独重放 `ran=27 / failures=0 / 10.43 s` 仍超门（D-1141-01 计时抖动，机器有其他会话在构建；不判红不计 PASS）；`ace-aac-syntax` 52/53（`aac1046_corpus_text` 8.29 s 超门，单独重放 7.03 s 通过）。- **未做 / 具名限制**：(a) **4× 样本（238,052 B）** 在解析器机器的 4,000,000 步上限处被拒（按裁定保留步数限制），且该返回码（4）与驱动里的 UTF-8 错误码（-4）相撞，表现为 `source.utf8`——这是一个诊断码冲突，另记 D-1142-13；(b) r5 第 1 项要求的「短外层期限、取消与超限清理」：桥进程墙钟走的是分档规则本身（`build_budget(abc).min(剩余期限)`），在分档规则第一版阈值下两次观察到 `bridge.deadline: exec deadline exceeded after 4.9999 s / 11.9994 s; owned tree terminated; cleanup completed=true`，事后无残留进程；最终阈值下桥阶段只需 1–2 s，外层期限 16–19 s 的 7 次尝试都在编译超时与成功之间跳，未重新打到桥超时；**取消路径未取证**；(c) 边界大档（48 s、150 s）只有计时外推，没有实测样本；(d) 全树 S 单包 `gen-next` 未在本修订重跑；(e) 2026-11-28 取证命令误删了 `plan-artifacts/plan-1142/prep/` 整目录（全部准备件，均为可重建的构建中间产物；收据、样本、探针、日志、工具与两份 dense ABC 未受影响），已从冻结提交重建簿记引用的 `prep/gen1-res60` 与 `prep/native-b16{,-semantic}` 并复现 16996 / 34001；本计划此前各节引用的其余 `prep/*` 目录不再存在。
- [~] T-04 补值形状与控制流
  - owner_stage: work。前置 T-01。处理 pipe、数组/切片/下标、match 与全局初始化，核真实执行与边界。V-03。
  - ◐ 2026-11-26（`78462696b`）：**控制台 `print` 端到端落地**（本批最大单一缺口，71 行）。绑定按内建引用解析（无声明行、无宿主符号表项）；定型对 int / char / 文本 / f32 / f64 单实参返回 unit，其余形态（bool、命名实参、双实参）具名拒绝；HIR 每个调用一条 unit 值表达式并按丢弃效果语句处理；MIR 展开为 text-display / char→文本 / 拼接 + 已声明的 `io_stdout`、`io_write_some` 平台调用（追加恰好一个 LF，与 AV console/1 合同一致），不新增线格式指令；av-core 把标准输出流能力列为已知系统原语（运行期授权仍在执行侧）；原生 hosted collections 车道把带文本的宿主实参整编为 TEXT 节点字节指针 + 字节长度，并对整个 hosted 程序放行 closures 家族单元（含自身无宿主导入的单元，预准入同步）。实测：`print("hi")` → `"hi
"`、`print(42)` → `"42
"`、`print('A')` → `"A
"`、`print(xs.len())` → `"2
"`、格式串与嵌套调用 → `"A
B
"`，均为真实 PE stdout 字节。矩阵 **34→36 PASS、0 回归、0 adapter_error**，74 行从 `bind.unresolved` 前进到下一真实缺口（`bind.unresolved` 99→32）。**残留**：`print(bool)` 无文本转换（具名缺口，记 KNOWN-DEBT）；数组字面量、复合赋值、记录字段写、方法体 `.` 接收者仍为 `hir.unsupported`。
  - **数组字面量的施工分析（供后续批次直接接手）**：`[e1, e2, ...]` 的定型已就绪（`array_type`/`array-lit` 系列在 `typecheck.at` 有分支），缺的是 HIR/MIR 构造面。MIR 只有 `ListNew` + `ListPush` 两条指令，且 `list_push` 的 HIR 声明车道必须是 `unit`（`verify_list_update`）——所以「把推送链当作数组值」不可行（initialize 需要一个 list 车道的值）。可行路径是在**语句层**展开：`let xs = [..]` 生成 1 条 `initialize(xs, list_new)` + 每个元素 1 条 `eval(push(xs, ei))`，其中推送表达式的 list 操作数用该 local 的 `read_op`（需确认列表 local 的 read 在 `lower_base` 折到 local 槽而不是 emit COPY）；每个推送需要一个**合成表达式 id**（现有 `expr_pos_fill = rows*9+2` 与 `[7rows,8rows)`/`[8rows,9rows)` 已占用，建议启用 `[10rows,12rows)` 并把 fill 提到 `12rows+2`，同时更新 `source_origin`/`source_row` 的回落）。其余出现位置（实参、返回值、嵌套字面量）需要同样的语句层展开或另行设计，不能只覆盖 `let`。
- **文本 module cell 端到端（`9a8b8691f`，2026-11-28 T-04）**：脚本级文本绑定是 module cell，原生 cell 层原先只收 int/bool，故一直是 `hir.unsupported`。这次打通五段：(1) `lower_expressions` 让视图通道的文本字面量登记为值表达式，包装行把该表达式上交；(2) `lower_global_initializers` 接受文本**视图** cell（owned 文本 cell 仍需 owned 车道的 cell 载体，保持编译侧拒绝），且仅当程序带控制台效果时接受——那正是走 closures wire family、由 collections 运行时携带 cell 的情形；(3) 脚本值为非标量时在编译侧拒绝（启动包装只承载标量入口，D-1142-09），不再落到桥上变成 `adapter_error`；(4) transcript 的 lane word 增加 `str`/`str_view`/`list`，worker 不再用 word 猜类型：`cell_type` 从 ABC 里扫该 cell 的访问指令、取操作数槽的实际类型并核对族，List 的元素通道因此不需要在 word 里拼；(5) `gen1-worker` 的 `native_bridge_route_module_with_cells` 把带非标量 cell 的 closures 程序路由到 collections 车道，`collections_lower::admit_layouts_lane` 相应接纳。**真实 PE**：`let s = "hello"` + `print(s)` → `hello`；`print(s.len())` → 5；`let v = s.view` + `print(v.len())` → 5；`let t = s` + `print(t.len())` → 5。**验证**（`prep/gen1-cell15`、`prep/native-b18{,-semantic}`）：矩阵 `cl-res44` **89 PASS** / 76 FAIL / 434 named_gap / 17 skip / 1 no_pair / **0 adapter_error**（wall 160.93 s）；`aac1050_mir` 串行 66/66；`ace-aac-gen1` PASS、`ace-aac-bridge` PASS；`ace-aac-syntax` 52/53（`aac1046_corpus_text` 8.20 s 超门，隔离 6.12 s 通过）。**过程中被验证网拦下的错误**：第一版同时放宽了「混合 script」（globals 与 fn 同处一个 script-item）并接受了 owned 文本 cell，矩阵出现 **6 个 `adapter_error`**（001/012/013/014/018 与 `string-global-replacement` 的文本尾值在标量车道的启动准入处失败）；逐项收紧后回到 0。
**仍开**：(a) **owned 文本 cell**（`var title Str = "..".clone()`）需要 owned 车道的 cell 载体；(b) **List cell**（`var items = [20, 22]`）：该形态整个程序解析成一个 `script-item`，里面既有模块级 `var` 也有 `fn main`；数组字面量的降低目前只在语句层（`lower_array_initializer` 要求 `let-stmt`/`var-stmt`），模块级 `auto-var-item` 拿不到该路径，`legacy.14_borrow.*` 与 `av.parity.1085.list-global` 因此仍拒绝；(c) r5 要求的 cell 验证项（初始化一次、覆盖/释放、借用、类型不匹配、初始化失败）目前只覆盖了「读」，未逐项做负控。
- **List cell 前置测量与准备（`f578f5754`，2026-11-28 T-04）**：只读测量（`facts` 模式，不改代码）确定 `var items = [20, 22]` + `fn main` 的形态——整段程序是一个 `script-item`，`items` 是模块级声明（lane 14 = `list<int>`），`main` 是它的第二个子项；**声明类别挂在名字行而不是 item 行**，所以按 item 行查类别的检查看不到声明。据此落地四项前置条件：`global_entry` 通过名字行/声明种类识别模块级声明（script-item 与 script tail 共用）、script-item 允许紧邻全局项出现模块项（fn/type/use/enum/public）、无尾值且声明 `main` 的脚本把入口让给函数、数组字面量降低接受模块级声明（`auto-var-item`）。矩阵 `cl-res45` 与上一收据**逐行零差异**（89 PASS / 76 FAIL / 434 named_gap / 0 adapter_error），故按「行为中性前置」提交。**`list-global` 本身仍未通过**：拒绝仍停在 `hir.unsupported 0 0..65`，标记法测得 `failed(row=1, code=-30)`（row 1 = script-item 子项）；下一步要从 `script_tail` 的返回值链继续定位。
- **List cell 端到端（`dd6ea1a48`，2026-11-29 T-04）**——**更正上一条的根因**：`DECL 4 4 items` 的第二个 4 是声明类别 `local_var_decl`，行 4 就是 `var-stmt` 本身，不存在「类别挂在名字行」。真实形态（标记转储，`prep/gen1-list7`）：`stmt(3) → var-stmt(4)`〔类别 4〕与 `stmt(12) → nested-fn-stmt(13)`〔类别 0，名字在其 `fn-tail(15)` 上，类别 1〕。即：共享文法把无标注模块 `var` 投影成程序级脚本项下的语句，binder 只在作用域恰为 `program` 时改判为全局（`binding.at` `build_declarations`），而 HIR 的脚本检查只认 `fn-item`——`items` 因此一直是函数体读不到的脚本局部；上一条改的 `script_tail`/`global_entry` 不在拒绝路径上。修法三处：(a) `binding.promote_module_script`——定义了 `main` 的脚本项，其顶层 `var`/`let` 语句改判为模块声明，驱动在 `bind_source` 之后、初始化排序之前调用；(b) `core_hir`——`supported_source_item`/`script_tail`/`script_defines_main` 认识 `nested-fn-stmt`，`script_tail` 跳过由自身 cell 初始化函数负责的模块声明；(c) `lower_array_initializer` 显式接收 lane（全局路径的合成局部行上没有类型事实，原读 `facts[local]` 恒为 0）。**真实 PE（`prep/gen1-list11`，干净构建）**：`var items = [20, 22]` + `fn main() int { return items[0] + items[1] }` → exit **42**；`var a = 1` + `fn main() int { return 2 }` → exit **2**。**矩阵 `cl-res46`**：89→**90 PASS**（+`av.parity.1085.list-global`，此前 `hir.unsupported`）/ 76 FAIL / 433 named_gap / **0 adapter_error**，逐行比对 PASS 丢失 0。固定组：`ace-aac`、`ace-aac-bridge`、`ace-aac-gen1` PASS；`ace-aac-syntax` **52/53**——唯一红 `aac1046_corpus_text` 是 parse 墙钟门（~8.2s），用改动前的原生驱动（`prep/native-b18*`，21:39 备）跑同一整组**同样 52/53、同一条、同超时**（对照 `t-ctrl-syntax`），单跑新旧驱动均 PASS（5.6s/6.5s），记为既有红、不充 PASS。过程记录：固定组须带 `AAC1046_NATIVE_DIR`/`AAC1047_NATIVE_DIR`/`AAC1053_GEN1_DIR` 及运行时库路径，先 `--prepare-only`；`gen1_corpus_sweep_ac_native_probes` 的 10s 门在同机其他会话并发构建时必红（`lang-1153/1156/1157` 在跑时 11.09s，结束后重放 10.79s 内 PASS）。**仍开**：定义了 `main` 的脚本同时带顶层语句（`a = 3`）被拒于「脚本入口与 `main` 冲突」，见 KNOWN-DEBT D-1142-13。
- **T-04 的 r5 cell 验证项盘点（`f63d08952`，2026-11-29）**——r5 第 4 条要求验证「初始化一次、覆盖/释放、借用、类型不匹配、初始化失败」。19 个探针在真实 PE 上逐项跑（`plan-artifacts` 的 `probes/cell/`，`prep/gen1-list11`/`gen1-list12`）。**已验证**：初始化一次（`var a = bump()` → exit 71，二次初始化会得 72；list `[bump(), bump()]` → 277，每元素一次）；标量 cell 覆盖（`x = 5` → 5；经函数写再写 → 49）；借用（`let v = items` → 42）；类型不匹配三条均编译侧拒绝（`x.len()` → `type.member`、`[1, "a"]` → `type.value`、`x + "a"` → `type.operator`）；初始化失败——编译期循环 `bind.initializer-cycle`、运行期越界下标初始化 `MBC-TRAP code=21`；另 `let` cell 写 `bind.immutable`、先声明后初始化的读取按初始化序得到 2。本批补的缺口：**模块 list cell 的下标写**（`lower_place_write` 的目标允许是模块 cell，仅限下标写，列表操作数取名字行已登记的访问）——`items[0] = 5` → exit **27**。矩阵 `cl-res47` 与 `cl-res46` 逐行零差异（90 / 76 / 433 / 0）；固定组 `ace-aac`/`ace-aac-bridge`/`ace-aac-gen1`/`ace-aac-host`/`ace-aac-incremental` PASS，`ace-aac-syntax` 52/53（仍是既有的 `aac1046_corpus_text`）。**未验证 / 未支持（T-04 因此保持 `[~]`）**：(1) **释放**没有可观察的验证手段；(2) 初始化失败的除零一例被路由到不支持 cell 的标量车道，得到 `gen1.scalar-trap`「module global cells are outside the mn surface」这一具名拒绝而非陷阱；(3) list cell 整体重新赋值 `items = [1, 2]` 与复合下标写 `items[1] += 1` 仍 `hir.unsupported`；(4) 无控制台效果的文本 cell（`let s = "hello"` + `s.len()`）仍 `hir.unsupported`。四项记入 KNOWN-DEBT D-1142-12。
- **T-04 续：list cell 的整体赋值与复合下标写（`9d056afb9`，2026-11-29，r6 第 1 条）**：`items = [1, 2]`——列表字面量先在写入所在函数体的私有局部里按语句层展开建好，再由 cell 的 setter 取该局部的读；`items[1] += 1`——复合下标写需要第二次读 cell，而 cell 没有局部槽，于是把同一次访问再登记为同一 getter 的调用（零实参，不进实参流；行号取在本语句其余合成行之上，因为实参流按表达式 id 升序）。**真实 PE（`prep/gen1-cell1`）**：`items = [1, 2]` 后求和 → exit **3**；`items[1] += 1` 后求和 → exit **43**；普通下标写仍 27、借用读仍 42、标量 cell 覆盖仍 5/6、`let` cell 写仍 `bind.immutable`。矩阵 `cl-res51` 与 `cl-res50` 逐行零差异（94 / 73 / 432 / 0）；固定组六组全 PASS（`ace-aac-syntax` 53/53，机器安静时 `aac1046_corpus_text` 过门），`semantic_conformance` 78/78、`aac1050_mir` 66/66。**过程记录**：复合下标写的「第二次读」连试四轮才对——前几轮都是我对实参流格式的推断错误（零实参调用不进实参流；登记需晚于本语句其余实参），最终照 `lower_expressions` 里首次 getter 登记的写法才通过；其间一度把已通过的普通下标写弄坏，由探针 `c12` 拦下。另有一次我把首轮构建误判为已结束而并发启动第二轮，两轮同写一个准备目录；之后的构建一律等完成通知再启动下一轮。
- **T-04 续：初始化除零的运行期陷阱（`f1c30d03c`，2026-11-29，r6 第 1 条）**——**更正此前的归因**：之前记的「被路由到不支持 cell 的标量车道」不成立。实测：带 cell 的程序除以非零正常（`4 / 2` → 2、`7 / 2` → 3）；除以零时 **PE 本来就以陷阱码 70 结束**，失败发生在 worker 的事后一步——退出码 70 触发「纯标量陷阱探针」重新降低并链接模块以取陷阱原因，而 ABC 线格式不带 cell 表，探针的准入门（`globals`/`init` 为空）拦不住带 cell 的模块，进去后降低才撞上「cell 不在 mn surface」。修法：`scalar_trap::observe` 对「任一函数访问 cell」的模块同样不做观测（`accesses_module_cells`），worker 如实报告 PE 的退出码。**真实 PE（`prep/gen1-div1`）**：五个带 cell 的除零探针 → exit **70**；非零除法对照 → 2；无 cell 的同形程序 → 70 且原因标签 `mn.trap.div-zero`。矩阵 `cl-res52` 逐行零差异（94 / 73 / 432 / 0）；五组 PASS，`ace-aac-syntax` 52/53（既有 `aac1046_corpus_text` 墙钟门）。带 cell 程序的陷阱原因由下一条的观测通道补上（trap 31）。
- **T-04 续：释放的原生运行时证据（`685f888b0`，2026-11-29，r6 第 2 条）**：collections 运行时本就带 PLAN-919 的按 owner 观测通道（`MN-EVT …` 写 stderr，默认关闭，开启不改变执行），Gen1 链路缺的只是接线。**桥**：`Options.observe_lifecycle`（默认关闭，关闭时不进线上字节）；开启时入口包装在入口前调用 `mn_coll_observe_enable`，并保留文本追踪（解码器要读它携带的资源摘要）。**worker**：新增观测面 `lifecycle`，仅显式请求时——打开桥开关、子进程不再把 `ACE_NATIVE_RESOURCE_DIAGNOSTICS` 固定为 0、stderr 上限由 4 KiB 提到解码器接受的 1 MiB；运行后用 PLAN-919 解码器校验（截断/超限、缺结束标记或缺资源观测都是拒绝，不出截断日志），结果放进 `evidence.lifecycle`。标量车道的入口包装没有该开关，请求时如实报「不可观测 + 原因」。**真实 PE 证据（`prep/gen1-rel1`，按资源 ID 对账）**：覆盖——`var items = [20, 22]` 后 `items = [1, 2]`：旧 List `id=1` 在 cell 处（frame 1 / slot 0）因 `replaced` 解除持有恰好一次、随即 free 恰好一次，发生在程序仍运行时、早于模块清理对新 List 的释放；新 List `id=2` 成为 cell 的值且程序返回 3（可读）；`allocs 2 / frees 2 / live 0`，24 个事件、stderr 2022 B。初始化失败——先分配 `[20, 22]` 再越界下标（trap 21）或除零（trap 31）：`allocs 1 / frees 1 / live 0`，`id=1` 只 free 一次。未请求时无事件通道、控制台字节干净。端到端测试三条在 `tests/aac-gen1/tests/gen1.rs`。回归：矩阵 `cl-res53` 逐行零差异；`ace-aac`/`ace-aac-bridge`/`ace-aac-gen1`（14/14）/`ace-aac-host`/`ace-aac-incremental` PASS，`ace-aac-syntax` 52/53（既有红）；`semantic_conformance` 78/78、`aac1050_mir` 66/66。**既有红（非本批）**：`aac1050_bridge::auto_text_abc_runs_through_bridge_av` 在本批之前的提交上同样失败（`bridge.capability: request capabilities differ from the typed closure`），该目标不在固定组里，需单独跑才可见。**流程发现**：桥的可执行文件是它自己包的 bin，循环脚本原先只重建 gen1 包的 bins，准备步骤会拷走旧桥；`cycle.sh`/`regress.sh` 已补重建（此前各批不涉及桥 crate，结论不受影响）。
- **T-04 续：无控制台效果的文本 cell（`6f281116d`，2026-11-29，r6 第 1 条最后一项）**：`let s = "hello"` + `fn main() int { return s.len() }` 此前 `hir.unsupported`。限制的真实原因是**线格式族**而非 cell 本身：带控制台效果的程序落在 closures 族，而「非标量 cell → collections 车道」的路由只定义在该族上；不带它的文本程序留在 owned 族，其 cell 载体只有标量。两次被否定的做法：(a) 只放开编译侧——编译通过但程序落到标量载体的车道（`mn.unsupported.global-carrier`）；(b) 让 owned profile 走 collections 车道——桥拒绝（`collections emitter requires av.collections/1`）。**做法**：`core_hir` 的文本视图 cell 不再要求控制台效果；`base_abc` 的编码器新增入参 `cell_family`，模块带非标量 cell（文本视图或 list）时也选 closures 族——与控制台效果选中它的是同一条路径。**真实 PE（`prep/gen1-txt1`）**：`s.len()` → 5、`s.view` + `s.len()` → 10、`s.len() + 35` → 40；带 `print` 的文本 cell 输出不变；`let` cell 写与 owned 文本 cell 仍拒；list cell 程序不变（42 / 3 / 42）。矩阵 `cl-res54` 逐行零差异（94 / 73 / 432 / **0 adapter_error**）；五组 PASS、`ace-aac-syntax` 52/53（既有红）；`semantic_conformance` 78/78、`aac1050_mir` 66/66。
- **T-04 的 r5/r6 cell 验证项：五项齐备（2026-11-29 核对）**——(1) 初始化一次：标量 `var a = bump()` → 71、list `[bump(), bump()]` → 277（真实 PE）；(2) 覆盖与释放：标量覆盖 5 / 49，list 下标写 27、整体赋值 3、复合下标写 43；释放有原生运行时事件——覆盖时旧 List 因 `replaced` 解除持有并恰好 free 一次、早于模块清理，新 List 可读（`685f888b0`）；(3) 借用：`let v = items` → 42；(4) 类型不匹配：三条编译侧拒绝；(5) 初始化失败：编译期循环 `bind.initializer-cycle`，运行期越界下标 trap 21、除零 trap 31，均已分配资源回收且无重复释放。**核对口径**：语料行（如 `av.parity.1085.list-global`）带配对的 AV 校验；本节的自写探针（`probes/cell|rel|div|txt/`）期望值由源码手工推得，没有另跑独立 oracle——r5 第 4 条的「独立 oracle 双验」对这批自写探针**未做**，如实记为未满。**T-04 仍保持 `[~]`**：其验收原文是「pipe、数组/切片/下标、match 与全局初始化」，其中数组下标与全局初始化已落地，切片（`legacy.14_borrow.012/013/014/015/016/018` 仍 `hir.unsupported`）与 match 的具名缺口（`av.parity.1083.*` 多行）未闭。
- **T-04 续：借用语料行的逐行分离（`f6477ec7f`，2026-11-29）**：`legacy.14_borrow` 六行此前笼统记为「切片缺口」。把尾值换成 `print` 以分离「降低」与「通道」后量清为四个问题（详见 KNOWN-DEBT D-1142-14）：(1) **原生程序车道没有文本/list 尾值通道**——012/013/018 的降低已能跑（`hello world`、`[hello, hello]`），语料期望 `channel: "text"`，而 worker 现行约定是「只承载 int 退出码」；这是可观测契约，**等用户裁定，未动**。(2) **元素为文本视图的数组字面量**（015）——HIR 文本正确，拒绝来自 `core_records.at` 的字面量 `-33`；放开后 av-core 拒绝 `mir.type.list-elem`（借用视图不能作元素）；「提升为 owned 拷贝」的实现尝试仍停在另一处未定位的类型检查，**九次构建后停手并回退，未提交**。(3) owned 文本 cell（原 D-1142-12a）。(4) 真切片语法 `s[0..5]` 定型即 `type.unresolved`，不在这些语料行里。**本批闭合的降低形态**：文本视图车道纳入值表达式降低；`.move` 作用在视图上按无运行期步骤的借用处理（`let t = s.move` 于模块文本 cell：真实 PE 输出 `hello` / 5）；顶层 `let` 声明的 list cell 走数组降低（`let xs = [x, y]` → 长度 2；`[x.view, y.view]` → 长度 2、和 30）。矩阵 `cl-res55` 逐行零差异（94 / 73 / 432 / 0——这些语料行本身卡在尾值通道，计数不变）；六组固定组全 PASS；`semantic_conformance` 78/78、`aac1050_mir` 66/66。**过程记录**：定位 015 用了五次标记构建才找到拒绝码的真正来源——同一个 `-33` 在 `core_hir.at`（`hir_type_error()`）、`core_records.at`、`core_atom_bound.at` 三处以不同写法出现，前几次只标记了第一处；另有两次构建因我的补丁脚本没处理文件换行格式 / 给不可变绑定赋值而作废。**诊断码要按数值查来源，不按函数名。**
- [~] T-05 补所有权、结果与数值
  - owner_stage: work。前置 T-01，按 T-04 已用的值形状联测。补 reborrow、移动、`?T`/`!T`、有符号和浮点语义。V-03。
  - ◐ 2026-11-26（`a2b0f825a`）：本轮落地三处并以真实 PE 复核。
    - **一行式 option 分支**：`is x { Some(v) -> { .. }; None -> { .. } }` 的分支分隔符是语法里的 `semi` token，`lower_option_match` 原先把它当作未知兄弟节点而整条 `hir.unsupported`。放行后实测：参数、`?int` 注解 `let`、局部 `let = Some(..)` 与换行式四种形态全部 exit 5。
    - **`x.view` 显式共享借用**：定型保留接收者车道（owned text 收窄为 view 车道）；HIR 对非文本车道沿用接收者自身的表达式（借用无运行期步骤）。实测 `let v = x.view; return v`→42、同一值两次借用 `v1 + v2`→84（重复共享借用合法）。
    - **`x.mut` 显式可变借用**：定型保留车道，HIR 同样沿用接收者表达式（排他性留给资源通道）。语料 `mut-*` 由 `type.member` 前进到下一缺口（`mut` 形参体内的字段写）。
    - **实测效果**：CL 矩阵计数不变（36 PASS / 78 FAIL / 485 named_gap / 0 adapter_error），但**借用族 20 行前进**（`legacy.14_borrow.001/002/005/006/007/008/009/010/012–015/017/018`、`av.parity.1086.{mut-reborrow,mut-resource,borrow-block,borrow-loop,return-local-view,mut-alias-rejected}`），**PASS 零回归**；`aac1050_mir` 串行仍 66/66。
  - **脚本顶层局部声明（2026-11-27 `8dc47b523`）**：`var a = 1` 在脚本里是 `var-stmt`（局部声明）而非模块项，故先前既不入 cell layouts、又被 `script_tail` 当未知语句拒绝，模块直接没有入口。修法三处：`script_tail` 接受 `let-stmt`/`var-stmt`；声明预扫把脚本顶层局部声明归到脚本 body；脚本 body 按其 kind 降级（cell 写 / 本地 assign）。实测 `var a = 1`+`1`→1、`var a = 1`+`a = 2`+`a`→2、`var a = 1`+`var b = 2`+`b`→2、`let x = 42`+`let v = x`+`v`→42；矩阵 44→**47 PASS**（+`legacy.03_variables.001_var/002_var_assign/003_var_mut`）/ 78 FAIL / 474 named_gap / 0 adapter_error，PASS 零回归；`aac1050_mir` 66/66、`ace-aac-gen1` 11/11 保持。
  - **MIR globals 落地（2026-11-27 `ec7ba6f93`）**：按 §5 路线 (a) 在 AAC 的 base MIR 实现模块 cell——`base_ir` 采用 PLAN-960 线码 0x38/0x39 作内部指令 id，`lower_base` 把 getter/setter 调用降为 `GLOBAL_GET`/`GLOBAL_SET` 并跳过无 body 的 intrinsic def（body pass 原先在此 trap），`verify_base` 校验 cell 越界与车道一致，`core_hir` 的 `emit_base_mir` 从 layouts 建 cell/访问表、撤掉「有 globals 即拒」的显式门、把脚本顶层赋值降到入口 body，并写出 cell transcript（`AAC1055_GLOBALS`；ABC 线格式按 PLAN-960 不带 cell 表），`gen1-worker` 据此填 bridge 的 `globals`/`initializers`。**实测**：矩阵 36→44 PASS（`legacy.03_variables.005_let_binding`、`av.parity.1085.script-import`、`legacy.14_borrow.002/005/006/007/009`），78 FAIL / 477 named_gap / 17 skip / 1 no_pair / **0 adapter_error**（receipt `c4a886a2…` 之后的 `cl-globals2`），PASS 零回归；`aac1050_mir` 串行 66/66；真实 PE 探针 `let x = 42` + `x`→42、跨 cell 初始化器→7、`var x int = 42` + `x = 5` + `x`→5。**残余**：未标注 `var`、全局以另一全局初始化后再读（`let v = x` + tail `v`）、未标注 `var` + 赋值仍 `hir.unsupported`（具名于 D-1142-06）。
  - **route (b) 尝试与否定（2026-11-26，未产生提交）**：按计划记录的路线 (b) 实现「脚本顶层绑定降为 script def 局部 + 语句逐条降低到脚本 body」：改完 `script_tail`（接受顶层赋值）、HIR 的 owner/读/声明预扫/block prefix/layouts 过滤与脚本 body 语句发射后，用 `hir-raw` 控制口读回 HIR 确认了根因——**脚本模块的顶层 `let`/`var` 是与 `script-item` 并列的独立模块项**，`first_child(links, script)` 的首元素就是尾表达式，绑定根本不在可降级的作用域内（强行过滤 layouts 会让入口失去初始化语句与槽，实测仍停在 `hir.reference`/`mir.base-profile`）。该路线已回退（worktree 回到 `ca2ddae55`），并以 §5 与 KNOWN-DEBT 的实测记录把 **路线 (a) 即 AAC MIR 的 globals 实现** 定为唯一路径。回退后复跑：矩阵 36 PASS / 78 FAIL / 485 named_gap / 0 adapter_error（receipt SHA-256 `c4a886a2…`，tools `fe6dbbb1…` 与上一批一致），`s4`/`view3`/`opt3` 探针仍 42/42/5。
  - **本次续批（`ca2ddae55`）**：D-1142-06 的第一层（`collect_global_facts` 把脚本 owner 当错误）已闭——20 行从 `type.global` 前进到 `mir.base-profile`（读/初始化）与 `hir.unsupported`（赋值/尾形态），矩阵 36/78/485/0 不变、PASS 零回归。第二层（`script_tail` 不收顶层赋值 + 脚本 body 未逐条降低）与第三层（**AAC 的 MIR 完全没有 globals 面**：`base_ir/lower_base/verify_base/base_abc` 中 `grep global` 零命中，HIR 的 getter/setter/initializer def 到 MIR 无处落地）仍开，详见 KNOWN-DEBT D-1142-06。
  - **第三层路径的实测取舍（2026-11-26）**：路线 (b)「把脚本顶层绑定降为 script def 局部」**已被实测否定**——脚本模块的顶层 `let`/`var` 是独立模块项，`script-item` 只含尾部语句（`first_child(links, script)` 的首元素即尾表达式），绑定不在可降级的作用域内。**只剩路线 (a)：在 AAC MIR 实现 globals**（globals 表 + `GlobalGet`/`GlobalSet` + 可变性验证 + ABC 全局段；`base_ir/lower_base/verify_base/base_abc` 四个文件，`checked_core_atom` 里 `control >= 4 && paged_len(layouts) > 0 → outside_base_profile()` 是当前显式拒绝点）。av-core 的 MIR/ABC 本身已支持 `MirModule.globals`/`GlobalGet`，故缺口纯在 AAC 生产侧。
  - **本轮暴露的三个下一层缺口（均具名）**：(1) 借用族的新前沿是脚本全局：第一层已闭，现停在 `mir.base-profile`/`hir.unsupported`（D-1142-06 第二/三层）；(2) `.view` 落在 owned text 上仍 `mir.type`（借用车道与接收槽车道不一致，需在 MIR 侧显式建视图槽）；(3) `print(bool)` 仍无文本转换（D-1142-03），`1122.*` 的多行 `print(a > b)` 因此停在 `type.argument`。`!T`（Result）的构造侧（`Ok(..)`/`Err(..)` 的 HIR 打包与 `is` 结果分支）本轮只完成定性：`err-ty` 定型已是 `Result<T,Str>`，但 HIR 缺结果标记行/打包 op，构成下一批工作。
  - **`!T`（Result）构造与 `is` 分支（2026-11-27 `4a808c8f5`）**：结果面从「只有定型车道」补到端到端。`core_records` 把结果车道记成**两臂标记行**（`result_marker()` = -5，Ok/Err 各一带载荷/错误车道）；`core_ops` 添六个 op（pack/guard/project × Ok/Err）；`core_hir` 让 `Ok(..)`/`Err(..)` 在其唯一载荷表达式上注册 variant pack，并新增 `lower_result_match`——Ok 守卫选臂、两臂各自投影自己的车道，臂体既接受块也接受单语句（`arm_block` 合成单语句块，使两臂始终是同一条 `if` 的分支，两臂都 `return` 的函数体因此仍只有一个出口）；`lower_base` 把六个 op 映到既有 `VARIANT_*` 指令（臂号进 detail 字，线格式零新增 opcode），并让结果投影**自带判别守卫**——于是 else 臂不需要额外 gate 块（曾试 gate 块 + 双守卫，被 `verify_blocks` 的重复块拒（`hir.reference`）与「根块出口必须恰为 return」两条同时卡住，予以撤回）；`verify_base`/`base_abc` 接受两臂结果标记并按 tag 14 / `"Result"` / Ok+Err 两臂编码。**真实 PE 实测**（`prep/gen1-res14c` 单请求探针）：`fn f() !int { return Ok(5) }` + `is r { Ok(n) -> { return n } Err(e) -> { return 0 } }` → exit **5**；`f(0)` 走 `Err("zero")` → Err 臂 → exit **3**；`print` 投影载荷 → stdout `"zero
"`（Err 载荷）与 `"10
"`（Ok 载荷）。**矩阵对照**：47 PASS / 78 FAIL / 474 named_gap / 17 skip / 1 no_pair / **0 adapter_error**，与 `cl-script1` 逐行比对 **PASS 零增零减**——语料的 Result 行（`legacy.16_option_result.020_result_propagate` 等）还差 `.?` 传播与单语句臂（`agg-is-stmt`，见 D-1142-08），故本批不动台账。**具名残余**：单语句/`return` 臂走 `agg-is-stmt`/`agg-match-arm` 节点，HIR 尚未降低（D-1142-08）；`.?` 传播未实现。
- [~] T-06 补闭包与泛型分派
  - owner_stage: work。前置 T-01。落捕获、间接调用、模板形参、实例化与约束反控。V-04。
  - **类型模板的源级单形化（`79e03b634`，2026-11-29，T-06 第一片）**：`type Box<T> { value T }` 这类带 `type_params` 的声明此前整体落在 `aac.pending-work`。新增 `aac/semantics/instances/instances_types.at`（类型级半边）：对每个**在用点已具体**的使用位（注解位 `generic-ty` 与构造位 `typed-ctor-expr` 的 `name<args>` 头部）改写为物化记录名、删除模板声明、按需（demand）把每份具体声明经与函数实例相同的驱动追加表写回；用点具体的实参按关键词车道规范化（`int`/`i32`/`bool`/`str`），仍是模板形参的实参不动（由外层函数实例物化时具体化）。`module_total` 由驱动的 roots 数传入，合并表与消费方的游标走法一致。**真实 PE（`prep/gen1-ty39`）**：`Box<int>` 构造 → exit **42**；`Box<int>`+`Box<bool>`（bool 字段分支）→ **11**；嵌套 `Box<Box<int>>` → **42**（构造体**体内**的使用位在头部改写跨度之外，各带自己的编辑——`nested_application` 只在祖先 `generic-ty` 注解或祖先构造头部 args 跨度内抑制）。**矩阵 `cl-res56`**：94→**95 PASS**（+`av.parity.1088.local-record-annotation`，原 `aac.pending-work`）/ 74 FAIL / 430 named_gap / **0 adapter_error**，PASS 丢失 0。`av.parity.1088.generic-record-wrong-argument` 由 named_gap 转 **FAIL**：`read<int>(Box<bool>{..})` 的 oracle 期望 verify 阶段 `source.type-mismatch`，现于 typecheck 阶段 `type.unresolved` 提前拒绝——按 r6 第 3 条保持 FAIL，诊断阶段对齐记为 T-06 余项。固定组六组 PASS；`aac1050_mir` 串行 66/66；`semantic_conformance` 串行 78/78。**过程记录**：本片从实施侧未提交的 WIP 接手，修了五处——(1) `suffix_of`/`spelling_of` 返回借用形参撞 owned Str 返回车道（E0308，改 `text + ""`）；(2) 合并表把元素数当模块数（改由 roots 传入 module_total）；(3) 模板删除循环漏 `t = t + 1` 的无限循环（烧尽 fuel/deadline，表现为 `resource.semantic`/`trap:Budget`）；(4) `arena_text`→`span_text` 机械改名把 `(ofs,len)` 语义改成 `(start,end)`（仅 ofs=0 的名字碰巧正确，ann-ty 实参插入为空）；(5) `typed-ctor-expr` 的头槽角色是 `ty` 不是 `name`（head 为 -1 时 `start_of` 负索引触发 `trap:ListIndex`）。**仍开（T-06）**：泛型函数与 `Box<bool>` 实参的 verify 阶段诊断对齐、约束（constraint）反控、跨模块实例、闭包捕获与间接调用。
  - **函数实例需求的记录物化（`7bcc64bb1`，2026-11-29，T-06 第二片）**：物化的函数实例会把自身签名与体内点名的类型模板具体化——`fn read<T>(b Box<T>)` 在 T=int 处实例化时**需求**记录 `Box_i32`。两半协同：(A) 函数侧 `concretize_annotation` 认识泛型应用（`ann-ty` 的 `generic` 角色，非 `word`），把 `name<args>` 头部整段改写为具体记录名；`concrete_fn_text` 新增体内行走（`[sig_end, body_end)` 内的 `generic-ty`/`typed-ctor-expr`，`nested_application` 抑制嵌套），体内注解与构造头部同样改写。(B) 类型侧对每个函数实例走 demand walk：按首个 demand 取形参值（类型码），在函数模板跨度内扫泛型应用，实参按 `concrete_type_spelling`（拼写）/`ty_suffix`（后缀）替换并 `register_instance`（按名去重）；用点扫描完全让出函数模板跨度（fn pass 拥有该文本含删除，避免编辑重叠），`concrete_application_name` 与类型扫描共用命名约定保证两侧记录身份一致。**真实 PE（`prep/gen1-ty53`）**：t4 类型全部解析、错配在 typecheck 以 `type.argument 34..58` 拒绝（oracle 仍要 verify/source.type-mismatch，诊断对齐另片）；t6 `fn wrap<T>(v T) Box<T> { return Box<T> { value: v } }` → `wrap<int>(41).value+1` → exit **42**；t1/t3 不变（42/42）。**矩阵 `cl-res57`**：95→**96 PASS**（+`av.parity.1088.generic-record-explicit`，原 `type.unresolved`）/ 74 FAIL / 429 named_gap / **0 adapter_error**，PASS 丢失 0。固定组：`ace-aac-gen1`/`ace-aac-bridge`/`ace-aac`/`ace-aac-host`/`ace-aac-incremental` PASS；`ace-aac-syntax` 52/53（既有 `aac1046_corpus_text` 墙钟门，隔离 8.83s 通过）；`aac1050_mir` 串行 66/66（首跑一红未捕获用例名，随后两次串行全绿，如实存疑）；`semantic_conformance` 串行 78/78。**过程记录**：(a) 自举 lowering 对 `let` 后接 `continue` 的循环体会产出引用越界清理局部（E0425 `l64_node_kind`），改嵌套 if 规避（与 `lower_value_if` 的既有教训同族）；(b) regress 组跑首round 18 红系被中止的上一 regress 遗留 rustc 进程占 CPU 所致的墙钟超时（D-1141-01 同族），静机复跑恢复；(c) t5（`fn pick<T>(..) T { if .. }`）在**基线同样** `source.syntax`——先存缺口，非本片回归。**仍开（T-06）**：1088/1122 族 type-mismatch 诊断的阶段与码对齐（13 行 FAIL 的专用片）、约束反控、跨模块实例、闭包捕获与间接调用、类型模板体内的嵌套泛型应用（`type Pair<T> { first Box<T> }`，decl_text 仅替换裸 ann-ty）。
  - **type-mismatch 诊断对齐（`22c61d949`，2026-11-30，T-06 第三片）**：oracle 按（阶段, 码）判分，判分器原先只信 `source.argument` 的自报阶段——现扩展到整个 `source.*` 族与无前缀的 `type-mismatch`（自带阶段的报告按自带比较，矛盾即 FAIL；单元测试扩展）。生产端新增五个 reason 码：**list 元素检查**——`List<T>.new([...])` 接受单数组实参并逐元素核对元素车道，错配报 resolve 阶段 `source.type-mismatch`（消息含 oracle 要的 "expected list element"，060/380 形状）；**显式实例化前置检查**——在实例 pass 改写掉调用**之前**，把 `<...>` 命名的类型实参代入形参注解（ann-ty 的 `generic` 角色→泛型应用递归、裸形参直接替换），与实参拼写下比较（表达式包装链下降到字面量/类型应用终节点），错配报 verify 阶段 `source.type-mismatch`（145/520）；**算子操作数错配**报 verify 阶段（150）；**调用非函数**报 resolve 阶段 `source.not-callable`。良构的显式实例化照常编译：`generic-record-explicit` 的代入比较相等不触发（真实 PE exit 42）。记录构造器的字段值合同保持 `type.argument`（aac1050_mir 冻结合同，mappings 循环按 record/fn 分流后回退——见下），float 位算子的 conformance 期望更新为 oracle 背书的新码。**矩阵 `cl-res60`**：96→**100 PASS**（+list-initializer/conflicting 曾翻/explicit/spaced/wrong-argument 中四行留 PASS）/ 70 FAIL / 429 named_gap / **0 adapter_error**，**PASS 丢失 0**；固定组六组 PASS；`aac1050_mir` 串行 66/66；`semantic_conformance` 串行 78/78（期望更新一处）。**过程记录**：(a) `concrete_annotation` 曾把目录表当字节竞技场读（span_text 读到 ofs/len 整数）——"正确的发射"其实是错误比较的巧合，475 误伤暴露后传入两个 arena 修复；(b) mappings 循环的 `mismatch_inference` 改动买了 1 行 corpus（100-conflicting）却破坏 aac1050/semantic_conformance 的多处冻结合同（记录构造器字段、命名实参、方法形参——均无 oracle 背书），**已回退**，100 行如实记 FAIL；(c) 380（value-if 作数组元素）的元素 fact=0——typing walk 未覆盖该位，记余项；(d) `explicit-type-wrong-count` 的 oracle 码是 `resolve:type-arity-mismatch`（新码族），现仍 instance.arity named_gap，记余项。**仍开（T-06）**：推断冲突的 resolve 码（需 solver 看到同一形参的多源供给）、1092 属性/instances 五行、`dispatch-false-assert` 的运行面、380 的 value-if 元素定型、arity 码、闭包捕获与间接调用、约束反控、跨模块实例。
  - **lambda 骨架（`66ae19372`，2026-11-30，T-06 第四片，WIP 如实提交）**：闭包运行面调研结论——`CreateClosure`/`CallClosure`（0x32/0x33）在 MIR lowering/verify/ABC/native closures_lower/AV 全链已存在，缺的只在语义三层。(1) **binder**：`lambda-param` 按 parameter_decl 声明，作用域是其 lambda 的 body（build_declarations 的作用域边界加 "lambda-body"）；(2) **typecheck**：derive 认识 `lambda-expr`——单表达式体取该表达式车道，块体取 return 值车道，参数车道从各 `lambda-param` 的 ann-ty fact 取，intern 为 function_kind（函数型局部由此经既有 `validate_indirect`/`call_closure` 链路可调用）；(3) **records**：`source_record_shapes` 给 lambda 行建闭包形状（definition=lambda 行，字段对=参数行+车道）；(4) **HIR**：lower_core 给每个 lambda 开独立函数（owner=lambda 行，参数进 locals），lower_expressions 在值位置发射 `create_closure_op(data=lambda 行)`——create_closure 的 lowering 经函数表按 defs 定位被调函数。**验证状态（如实）**：全 S 自举编译通过；矩阵 `cl-res61` 与 cl-res60 逐行零差异（100 PASS / 70 FAIL / 0 adapter_error，PASS 丢失 0）；固定组六组 PASS；`aac1050_mir` 串行 66/66；`semantic_conformance` 串行 78/78。**探针 c1（`fn main` 内 `let f = (x int) => {..return..}; f(11)`）仍拒**：`type.unresolved`——typecheck 的参数注解定型扫描未覆盖 lambda-param 行（体内 `x` fact=0 → 体车道 0 → lambda 车道 0），这是本片的下一环。**捕获未做**：ABC wire 的 create_closure 字（dst+target，captures=0）不带捕获表；这是 T-06 的下一子阶段（见下条 T-06 子阶段登记），消费端已支持捕获、无需跨项目变更——corpus 030/100（捕获）与 090（script 顶层 cell 装闭包值，cell 车道限制）均未动。**过程记录**：(a) 自举编译器的 AAC 函数体**不支持 `else if`**（cad4aa986 既有记录的又一实例），lower_core 的 lambda/fn 分支改 `else { if }` 嵌套；(b) 二分定位语法错用了 git stash 逐文件法（binding→typecheck→records→core_hir 各一轮 prepare，每轮 5-8 分钟）。
  - **无捕获块体闭包跑出真实 PE（`1c3603b4a`，2026-11-30，T-06 第四片续）**：骨架片的两处定型缺口与两处 lowering 缺口收口：(1) **参数车道预扫描**——lambda-param 的车道在其注解定型后、不动点**之前**独立回写（原来的回写放在 lambda 分支内，体内表达式读参数行 fact 形成循环依赖、永不收敛）；(2) **body 包装下降**——`lambda-body` 是包装节点（role "body" 落在包装上），单表达式体与块体都需下降一层再判；块体的语句列表是 `stmt` 包装，return 车道扫描需再下降一层；(3) **owner 边界**——owners 表把 lambda-body 当作 owner 分界（体内表达式的 owner=lambda 行，与 lower_core 的 lambda 函数 owner 一致），否则 hir.owner；(4) **后续参数作用域**——`lambda-param-tail` 的声明作用域需上推到 `lambda-params`（第二参数此前 bind.unresolved）。**验证**：探针 c3（`let f = (x int) => { return x + 1 }; return f(41)`）→ MIR `aac.base-mir/1` 407 B，经 Gen1 worker 跑出**真实 PE exit 42**（`prep/gen1-ty116`）；矩阵 `cl-res62` 与 cl-res60 逐行零差异（100 PASS / 70 FAIL / 429 named_gap / 0 adapter_error，PASS 丢失 0）；固定组六组 PASS（`ace-aac-syntax` 52/53 既有 `aac1046_corpus_text` 墙钟门）；`aac1050_mir` 串行 66/66；`semantic_conformance` 串行 78/78。**仍开**：c1（捕获外层局部 base）停在 `hir.owner 93..97`——捕获需要 ABC 的 create_closure wire 携带捕获表（跨 ABC/AV/native/bridge 协议变更）；c4（双闭包、双参数）停在 `hir.owner`（owner 链/形参顺序的下一环，可能同属捕获前置）；c2（单表达式体）已达 MIR 前一步的 HIR 缺口（lower_core 的 lambda 函数只收块体，单表达式体需合成块）；corpus 030/090/100 均未动。
  - **lambda 体内的局部归属 lambda（`0ee32c21a`，2026-11-30，T-06 第四片续二）**：locals pass 上溯 owner 时跳过 lambda（lambda 行无 function_decl 类别）直到外层具名函数——lambda 体内的 `let y` 因此挂在 main 名下，而读 y 的表达式挂在 lambda 名下，owner 校验拒绝。修复：上溯在 lambda-body 停止并取 lambda 行为 owner。**真实 PE（`prep/gen1-ty117`）**：c4（两个闭包各双参数 + 嵌套调用 `add(scale(20), 2)`）→ exit **42**；c3 不变 42；c1（捕获外层局部）仍 `hir.owner 93..97`——捕获是 **T-06 的子阶段**（不另立项；T-06 验收原文即含「落捕获」）：消费端已具备捕获能力（AV 的 `MirInstr::CreateClosure { captures }` 与 native `closures_lower` 的 ENV_GET 链），缺的只是 AAC 生产端五处（HIR 捕获登记、lower_base 捕获列表、base_abc 的 create_closure wire 字、verify_base 校验、负控诊断），全部在本计划 SD-01/SD-02 的语义范围内、同仓同步升级。**验证**：矩阵 `cl-res63` 与 cl-res62 逐行零差异（100 PASS / 70 FAIL / 429 named_gap / 0 adapter_error）；固定组六组 PASS（`target/runtime-dev` 的两个运行时库再次被清空——同一已知环境事故再现，重建后 gen1 组复跑 PASS）；`aac1050_mir` 串行 66/66；`semantic_conformance` 串行 78/78。
  - **数值宽度错配按 oracle 分阶段（`fb181e5ed`，2026-11-30）**：oracle 对算子错配按「什么不一致」分阶段——两个数值车道宽度不同报 resolve（`av.parity.1122.implicit-float-rejected`：`u64 + f64`），跨非数值车道（比较链）报 verify（`spaced-comparison`）。`binary_type` 在 `left != right` 时按 `numeric_type` 双真选 `mismatch_numeric()`（resolve），否则维持 `mismatch_compare()`（verify）；driver 两者都命名 `source.type-mismatch` 并携带各自阶段。**矩阵 `cl-res64`**：100→**101 PASS**（+implicit-float-rejected）/ 69 FAIL / 429 named_gap / **0 adapter_error**，PASS 丢失 0；固定组六组 PASS（`ace-aac-syntax` 52/53 既有 `aac1046_corpus_text` 墙钟门）；`aac1050_mir` 串行 66/66；`semantic_conformance` 串行 78/78。
  - **属性诊断按 oracle 分码（`8a693b541`，2026-11-30，T-06 第五片）**：属性目录的三个裁决按 oracle 分开：集外属性名 → `source.attribute-unknown`（resolve），已知属性在不对的 owner 上 → `source.attribute-position`（原冻结码 `type.annotation-owner`），同一 owner 重复属性 → `source.attribute-duplicate`（binder 层按 (owner,name) 已见表检测）；三条报告行均自带 resolve 阶段，catalog 报告路径加阶段后缀。conformance 的位置用例期望更新为 oracle 背书的新码。**矩阵 `cl-res65`**：101→**104 PASS**（+unknown-attribute/duplicate-test-attribute/test-attribute-on-record）/ 66 FAIL / 429 named_gap / **0 adapter_error**，PASS 丢失 0；固定组六组全 PASS；`aac1050_mir` 串行 66/66；`semantic_conformance` 串行 78/78。**仍开**：`1092.with-requires-a-nominal-witness`（source.instances-bound）与 `with-rejects-a-duplicate-parameter`（source.attribute-duplicate 的 with 参数形态）需 spec/约束语义。
  - **调用非函数按 oracle 命名（`f14b23f06` 后一提交，2026-11-30）**：typing 路径的「callee 不是函数」拒绝原用 `type.argument`，oracle 要 resolve 阶段 `source.not-callable`（间接校验路径已是）——改 derive 的同站点。**矩阵 `cl-res66`**：104→**105 PASS**（+`av.parity.1081.not-callable`）/ 65 FAIL / 429 named_gap / **0 adapter_error**，PASS 丢失 0；固定组六组全 PASS；`aac1050_mir` 串行 66/66；`semantic_conformance` 串行 78/78。
  - **模块族诊断按 oracle 命名（`5c6b14d306`，2026-11-30）**：模块拒绝的四个既有检查改发 oracle 的 resolve 阶段码——模块/成员不存在 → `source.module-missing`、私有名 → `source.module-private`、导入环 → `source.module-cycle`、初始化环 → `source.module-init-cycle`（此前分别是 bind.module/private/import-cycle/initializer-cycle）；initializer 报告路径补自带阶段（此前无阶段走后缀，被记 named_gap）；gap 台账的族映射把 source 族除 syntax/utf8 外归 resolve。conformance 四处冻结期望更新为 oracle 名。**矩阵 `cl-res68`**：105→**110 PASS**（+missing-import/private-import/cyclic-import/private-record-extension/initializer-cycle）/ 60 FAIL / 429 named_gap / **0 adapter_error**，PASS 丢失 0；固定组六组 PASS；`aac1050_mir` 串行 66/66；`semantic_conformance` 串行 78/78。
  - **原型无定义 → source.unresolved（`b1d884b8f` 上一提交，2026-11-30）**：binder 的原型关联在无实现时原用 `bind.unresolved`；oracle 要 resolve 阶段 `source.unresolved`——该站点独立成码并在报告行带阶段，conformance 的 220-prototype-no-body 期望更新。**矩阵 `cl-res69`**：110→**111 PASS**（+`av.parity.1080.prototype-no-body`）/ 59 FAIL / 429 named_gap / **0 adapter_error**，PASS 丢失 0；固定组六组 PASS；`aac1050_mir` 串行 66/66；`semantic_conformance` 串行 78/78。
  - **未处理的 Option（`6d7e2a0f9` 上一提交，2026-11-30）**：`let n u64 = "..".parse_u64()`（值车道是 Option、目标不是）在 let/赋值位置报 oracle 的 verify 阶段 `source.type-mismatch`（`mismatch_option()`，`code == type_value()` 时启用）；return 位置保持 `type.return`（嵌套 option 身份的 conformance 用例不变）。**矩阵 `cl-res71`**：111→**112 PASS**（+`av.parity.1122.option-needs-handling`）/ 58 FAIL / 429 named_gap / **0 adapter_error**，PASS 丢失 0；固定组六组 PASS（semantic 驱动在组跑内一次瞬态准备失败，重备后通过）；`aac1050_mir` 串行 66/66；`semantic_conformance` 串行 78/78。
  - **T-06 子阶段登记：闭包捕获（下一工作单元，非独立计划）**：范围与验收——(a) HIR：lambda 体内引用外层局部时在 create_closure 表达式上登记捕获来源（局部行 + 捕获种类：标量按值、文本/记录按 move 或 borrow，与 AV 合同一致）；(b) `lower_base`：把捕获来源映射为 `create_closure_instruction` 的捕获列表（线格式扩展为 dst、target、count、(src_slot, kind)*）；(c) `base_abc`：按新字编码，解码端同步；(d) `verify_base`：校验捕获槽存在、已初始化、种类合法；(e) 负控：捕获未初始化、跨 yield 借用、move 后使用保持既有拒绝。验收：corpus 030/100 与 `av.parity.1081.nested-fn-capture` 走原 oracle；c1 探针（捕获外层 `base`）跑出真实 PE；矩阵零 PASS 丢失、六固定组与两串行套件保持绿。消费端（AV `MirInstr::CreateClosure { captures }`、native `closures_lower` ENV_GET）已实现，改动限于 AAC 生产端与线格式的同仓同步升级。
  - **捕获子阶段落地（`00b3dd2394`，2026-11-30，T-06 子阶段 (a)–(e)）**：**HIR 捕获登记**——lambda 体内读外层函数局部时，为该 local 造一条合成 read 作为闭包表达式的实参（走普通实参求值，创建时按值拷贝），体内读改写为新 op `env_get`（捕获序在 data）。**线格式**——全部按 av-core 已冻结的布局写，未改 Rust、未改协议：create-closure `(dst, callee, count, (kind, slot)*)`、env-get `u32 dst, u16 field`、被调函数的 env 布局声明 `(flag, count, type_idx*)`；无声明函数仍写历史单字节 0。**lowering/verify**——create_closure 的捕获对在 stage-1 实参机制里发射（stage-0 白名单补入）；verify 校验捕获对（kind=0、槽存在）、env_get 的 index 与 lane；base_abc 按 lane→wire type 映射写 env 类型。**验证**：c1（捕获 `base`）、c3（无捕获）、c4（双闭包）经 `abc-av-run` 解码 → AV 校验 → AV 执行，三例 **value 42**（ABC 644/412/706 B，2–3 函数）——与源码手算一致（19+22+1）。**PE 面具名边界**：native 车道的 `EnvGet` 未实现（PLAN-972 的 closure-env unit），030 由 adapter_error 改为具名 gap `gen1.native-closure-env`（owner **PLAN-972**）。**矩阵 `cl-res74`**：112 PASS / 58 FAIL / 429 named_gap / **0 adapter_error**；固定组 PASS（`ace-aac-syntax` 52/53 既有墙钟门；`ace-aac-gen1` 组内 sweep 计时门抖动，静机复跑 PASS）；`aac1050_mir` 串行 66/66；`semantic_conformance` 串行 78/78。**过程记录**：(a) op 号 54 与 `char_literal_op` 撞号——env_get 改 65（症状是转储把 env_get 显示成 char_lit、verify 报 hir.type）；(b) 通用实参展开在 stage-0 末尾，create_closure 的发射必须移到 stage-1 区且 stage-0 白名单补 `create_closure_op`（否则 `mir.base-profile`）；(c) env 声明只在 flag=1 时写 count+types（flag=0 单字节，否则 ABC 解码错位 `abc.decode.truncated`）；(d) env span 目录须对**所有**模块无条件初始化（非闭包程序曾 `trap:ListIndex`）。
  - **嵌套具名函数捕获拒绝（`4c00874a02`，2026-11-30，T-06）**：具名嵌套函数不是闭包，读取外层函数局部必须是 `source.nested-fn-no-capture`（resolve）。binder 在绑定收尾加后置扫描 `reject_nested_captures`：读方 holder 为 `nested-fn-stmt`、外层声明属于某个具名函数（`declaring_item >= 0 && declaring_item != holder`）时拒绝；脚本级绑定与同函数内局部放行。**过程记录**：谓词初版过宽，误伤脚本顶层模块 cell（`list-global` PASS→named_gap、`dependency-script-refusal` 超时），按「声明属于具名函数」收紧后恢复。
  - **带返回注解的 lambda 体（`65151012b4`，2026-11-30，T-06）**：lambda 的 `typed-body` 形态（体前声明结果车道）收口——`body` 角色回退 `typed-body`、参数作用域落在 `lambda-body`、owners 表以 lambda-body 为界；typecheck 取声明结果与体内 return 车道比较，错配报 verify 阶段 `source.type-mismatch`（`mismatch_closure`）。
  - **单表达式体 lambda 的 HIR 合成（`344f8a28fa`，2026-11-30，T-06）**：`lower_core` 的 lambda 函数此前只收块体；单表达式体在同一 lambda 名下合成语句块（合成行取 `row_count(ast)*22 + row`，体内表达式出 `return_exit`），闭包因此可走完整 lowering。
  - **三片合并验证**：矩阵 `cl-res78`（在 `00b3dd2394` 的 cl-res75 = 112 PASS 之上）**115 PASS / 56 FAIL / 428 named_gap / 0 adapter_error**，逐行比较零 PASS 丢失；固定组六组 PASS；`aac1050_mir` 串行 66/66；`semantic_conformance` 串行 78/78。捕获闭包在 native PE 车道仍具名 gap `gen1.native-closure-env`（owner PLAN-972，缺 EnvGet unit），AV 重读三例 value 42。

  - **spec 名义见证：with 约束与 spec 形参（`06e9e4d938`，2026-11-30，T-06）**：新增 `aac/semantics/specs.at`——`spec_owner`/`nominal_owner` 从车道取声明行，`declaration_claims` 读 `type X as S` 的 `specs` 列表（首项在列表自身、后续在 `as-spec-tail`），`type_name_table`/`spec_row_by_name`/`argument_type_row`（实参表达式下降到构造函数调用/花括号构造，非声明名义即放行）为两侧共用。**resolve 侧**：`declarations.verify_with_witnesses` 在声明目录之后运行——`#[with(T as S)]` 的约束对与调用点按位配对，实参类型不声明 S 时返回 `source.instances-bound`（新码 -96）；`#[with(T)]` 无约束不触发。**typecheck 侧**：`spec-item` 按 `type_decl` 绑定（`Op` 注释解析为名义车道），`member_type` 对 spec 拥有者的成员走 `spec_member_type`（spec 方法不建声明行，按 ret-ty 与形参注解 fact 现算 callable）；mappings 循环在形参为 spec 车道时只接受声明了该 spec 的名义实参，否则 `source.type-mismatch`（新码 -97，报告自带 verify 阶段）。**矩阵 `cl-res80`**：115→**118 PASS**（+`av.parity.1088.dispatch-unclaimed`、`av.parity.1092.with-requires-a-nominal-witness`、`av.parity.1092.with-rejects-a-duplicate-parameter`）/ 53 FAIL / 428 named_gap / **0 adapter_error**，逐行比较 **PASS 丢失 0**；满足见证的 `with-satisfied` 探针不误报（仍停在 T 未具体化的 `type.unresolved`，named_gap 不变）。固定组：`ace-aac-gen1`（首跑 sweep 墙钟门 11.46s 红、静机复跑 PASS）、`ace-aac-bridge`/`ace-aac`/`ace-aac-host`/`ace-aac-incremental` PASS；`ace-aac-syntax` 52/53（既有 `aac1046_corpus_text` 墙钟门 8.4s）；`aac1050_mir` 串行 66/66；`semantic_conformance` 串行 78/78（首跑 77/78 一处墙钟抖动、复跑全绿）。**过程记录**：(a) bootstrap 的**关键字不可作局部名**——`let spec = ..` 让整段函数被语法恢复吞掉，报错落在下一个函数的参数表 `expected ',' or ')'`，单文件语法检查 + 二分才定位；(b) `fn-item` 上既无 `name` 也无 `params`（二者都在 `fn-tail`），见证检查最初因此静默跳过；`callee_name_of` 必须复用 binder 的 `direct_callee`（postfix/atom 形状），不能只沿 first_child 下探；(c) 自举车道类型：paged 表是 `List<List<int>>`，形参写成 `List<int>` 会被自举编译器以 `source.type-mismatch expected list, found list` 拒绝。

  - **列表 HOF 谓词车道与 lambda 局部 return 归属（`3bddd69c5f`，2026-11-30，T-06）**：三处：(1) `builtin_member_call` 新增 filter/find/any/all/reduce——接收者须是 `List<T>`，闭包实参车道 `function_kind`，谓词结果必须是 `bool`（reduce 的步进结果与初值须是元素车道），否则 resolve 阶段 `source.type-mismatch`（新码 `mismatch_predicate` -98）；实参车道未落定时延迟（返回 0、不动点重访）。(2) **返回面缺陷**：`derive` 把 `builtin_member_call` 的**一切负值**当作“不是内建”而继续下落，导致谓词拒绝被吞成 `type.unresolved`——改为 `-1` 才是“非内建”，其余负码如实上抛；`validate` 的同处守卫同步改为 `== -1`。(3) lambda-as-function：`enclosing_function` 在 `lambda-expr` 处停止（返回 -1），lambda 体内的 `return` 不再按外层具名函数的返回车道判定；`validate` 的 return 分支在无外层函数时以实际车道为准。(4) 顺带修正 list 字面量元素表：`array-elem-tail` 的元素是 `comma expr` 中的 `expr` 子节点（原先取 first_child 得到逗号，多元素字面量因此永不收敛），并让 `array-conditional-elem` 元素按其自身车道参与核对。**矩阵 `cl-res83`**：118→**119 PASS**（+`av.parity.1088.filter-wrong-predicate`，原 `type.unresolved`）/ 52 FAIL / 428 named_gap / **0 adapter_error**，PASS 丢失 0；`filter-ok`（谓词返回 bool）与 `find/any/all` 越过 typecheck、停在 HIR 的 `hir.unsupported`（列表 HOF 的 lowering 未实现，记为下一片）。固定组五组 PASS、`ace-aac-syntax` 52/53（既有 `aac1046_corpus_text` 墙钟门 8.3s）；`aac1050_mir` 串行 66/66、`semantic_conformance` 串行 78/78（须用当轮 `prepare-native` 重备的 native 目录，旧目录的驱动指纹会让整组 66 红）。**过程记录**：(a) 诊断码 -98 初次实现时“不生效”，根因不是码冲突而是上述 derive 吞负值；(b) `builtin_member_call` 需要 fuel/deadline（reduce 的 Option 车道要 intern），四处调用点（derive/validate/core_hir×2）同步；(c) 多元素 list 字面量的类型化修复顺带让 `List<int>.new([1,2])` 越过 typecheck（lowering 仍 `hir.reference`）。**仍开**：380 `conditional-list-type-mismatch`（value-if 元素的车道仍未落定，`array-conditional-elem` 的元素事实路径待查）、`List<T>.new` 的 lowering、HOF 的 lowering/运行面。

  - **未定义参数化类型与 spec 成员歧义（`4acf5c6736`，2026-11-30/12-01，T-06）**：(1) **source.undefined**——声明行注解在类型化后 fact 仍为 0 时，若注解是泛型应用（`ann-ty` 的 `generic`）且头部名字在 binder 侧完全未解析（`uses[head] < 0`），报 resolve 阶段 `source.undefined`（新码 -75），报告消息按头部拼写动态渲染为 ``no parameterized type named `X` ``（驱动内 `annotation_head_word`），不再落在 `type.unresolved`。(2) **ambiguous-candidates**——`type Both as A, B` 这类多 spec 遵从的类型，自身无该成员时按 claimed specs 逐个查 `spec-member`：恰一个提供 → 用其签名（result/形参注解 fact 现算 callable），两个及以上提供 → resolve 阶段 `ambiguous-candidates`（新码 -76，无前缀码；判分器 `stated_diagnostic` 的信任名单从 `source.*`/`type-mismatch` 扩到该码，附单元测试）；零个提供保持 `type.member`。`specs.at` 新增 `claimed_specs` 枚举遵从列表。**矩阵 `cl-res86`**：119→**121 PASS**（+`av.parity.1088.local-record-missing`、`av.parity.1088.spec-default-ambiguity`）/ 50 FAIL / 428 named_gap / **0 adapter_error**，PASS 丢失 0；固定组五组 PASS、`ace-aac-syntax` 52/53（既有 `aac1046_corpus_text` 墙钟门 8.2s）；`aac1050_mir` 串行 66/66、`semantic_conformance` 串行 78/78。**过程记录**：(a) 新码初版取 -70/-72，与 `instances_core` 的 instance_unsupported/instance_arity 撞号，`answer<int,bool>()` 的冻结期望因此渲染成 `ambiguous-candidates`——改用空闲的 -75/-76 后恢复；码位分配须先全仓比对（与 op 号撞号同族教训）。(b) 遵从类型的成员解析只在该类型自身无同名成员时发生，`spec-own` 探针（类型自带方法）不误报歧义。

  - **T-06 余项状态（2026-12-01，接手者请注意）**：(1) ~~380~~ 与 (2) ~~template-method-explicit-non-template~~ 已由下一片 `189fb26904` 闭合（当时记录的两条定位线索——元素真实形状、成员位父链——均已实测并据此修复）。(3) **`generic-enum-missing-method-type`** 仍停在 parse（generic enum 语法面未开）。(4) 列表 HOF（filter/find/any/all/reduce）与 `List<T>.new` 已越过 typecheck、停在 `hir.unsupported`/`hir.reference`——lowering 是下一片。(5) **成员位模板方法未实例化**：`Math.scale<int,2>(21)`、`Box{..}.add<int>(22)` 这类带 `type_params` 的成员显式应用在 `postfix_type` 里主动延迟（返回 0），仍落 `aac.pending-work`（成功 oracle 行，named_gap）；`template-method-explicit-argument-kind`（`scale<2,int>` → `source.instances-argument-kind`）同属该片。

  - **条件列表元素车道与成员位显式实例拒绝（`189fb26904`，2026-12-01，T-06）**：两处此前定位不明的行，均以「按源码区间转储 AST 行」实测后修复。(1) **380 `conditional-list-type-mismatch`**——`[if c { v }]` 在 auto 面的真实形状是 `array-lit → array-elems → expr(head) → unary-expr → age-if-expr`（**无 else 的共享条件值形**），`conditional_value` 对该形恒返回 0，故元素车道永不为 0。新增 `conditional_element_lane`：else-less 的 `age-if-expr` 取其 `then.value` 的车道；`array_type` 的首元素/后续元素与 list-new 的元素核对在三处用它兜底（其余未定型元素仍延迟）。`List<int>.new([if false { true }])` → 元素 bool ≠ int → resolve 阶段 `source.type-mismatch`。(2) **`template-method-explicit-non-template`**——`recv.member<T>(args)` 在 auto 面**不是 `generic-call`**，而是把整个调用吞进 `postfix-step`（`ident(member)` + `instance-args(iargs)` + `args`），不生成 `call` 节点，postfix 车道停在成员的函数车道（表现为 `type.return`）。`postfix_type` 在应用成员前检查步骤的 `iargs`：目标成员（`member_definition`）的 `fn-tail` 无 `type_params` → resolve 阶段 `source.instances-unsupported`（新码 -77）；有 `type_params`（模板方法）则继续延迟，不误伤。**矩阵 `cl-res87`**：121→**123 PASS**（+上述两行）/ 48 FAIL / 428 named_gap / **0 adapter_error**，PASS 丢失 0；对照组（模板方法、`instance.arity`、`source.undefined`、`filter-wrong-predicate`、`List<int>.new([1,2])`）行为不变。固定组：`ace-aac-bridge`/`ace-aac`/`ace-aac-host`/`ace-aac-incremental` PASS；`ace-aac-syntax` 52/53（既有 `aac1046_corpus_text` 墙钟门 8.26s）；`ace-aac-gen1` 的 `gen1_corpus_sweep_ac_native_probes` 计时门在机器被其它会话构建占用时红（10.0s）、复跑 PASS。`aac1050_mir` 串行 66/66；`semantic_conformance` 串行 78/78。**过程记录**：(a) 此前两轮「插桩零输出」是**转储被后跑的探针同路径覆盖**以及**检查点位于报错行之后**所致，并非分支未触发；改为在 `validate` 入口按源码区间整表转储后一次看清。(b) `tag` 是自举方言关键字，不可作参数名（与 `is`、`spec` 同族）。(c) 本机同时有其它会话在别的 worktree 跑构建（共用 CPU、不共用 target 锁），墙钟类门会抖动；判定以静机复跑为准并如实记录。

- [~] T-07 补编译期边界及组合
  - owner_stage: work。前置 T-01，用到实例语义时消费 T-06。跑静态分支、循环、宏、标注、展开和预算。V-04。
  - **编译期边界的静态拒绝层（`89c5412a80`，2026-12-01，T-07 首片）**：矩阵里 `aac.pending-work/1` 共 200 行 = effects 93 / foreign 55 / templates 26 / **compile-time 26**（后两类按原分工分别归 T-08/T-09 与实例面）。compile-time 的 26 行中 **11 行是 resolve 阶段的边界拒绝**，其规则只取决于源码形状与已授权能力，不需要 CT 求值器。新增 `aac/semantics/ct_bounds.at`，在驱动的声明目录与 spec 见证检查之后、deferred 上报**之前**运行（仅扫用户模块，`origin_of == 0`；追加的内建 std 不参与）：(1) `#name(args)` 的宏名不在已知集（add/debug/info/warn/error）→ `source.undefined`；(2) `#if` 条件里的 `sys.<fact>` 不是已登记事实（current/path）→ `source.cte.in-name`；(3) `#for` 的范围字面量（`0..1025`，含 `..=`）迭代数超过 1024 → `source.cte.in-budget`；(4) `#{ .. }` 沿包装链取到的终节点是文本/列表/对象字面量或记录构造 → `cte.type/value-domain`（CT 值域仅标量）；(5) `#{ f(..) }` 的被调函数**传递闭包内**调用控制台 `print`（按函数名做不动点标记）→ `cte.capability/denied`。五个新码 -65..-69（避开 instance 码族 -70..-73）。**明确不做**的三条：`metadata-without-capability` 与成功行 `metadata` 只差 caps（`cte.meta.fields/v1`），AAC 编译入口拿不到能力集，无法诚实判定；`capability-revoked`（缺 `ac.source.cte.scalar/v1`）同因；`compile-time-frame-budget`（`#{ rec(0) }` 无限递归 → `cte.resource/Frames`）需要真求值。三者仍为 pending。判分器 `stated_diagnostic` 的信任名单扩到 `cte.*` 前缀（附单元测试）。**矩阵 `cl-res88`**：123→**129 PASS**（六条边界行全部由 named_gap 转 PASS）/ 48 FAIL / 422 named_gap / **0 adapter_error**，PASS 丢失 0、**无 named_gap→FAIL**；成功形对照（`#{ sum(20,22) }`、`#add(19,23)`、`#if true`、`#for i in 0..3`）仍为 pending，未被误拒。判分器单元测试 15/15；固定组：`ace-aac-gen1`/`ace-aac-bridge`/`ace-aac`/`ace-aac-host`/`ace-aac-incremental` PASS，`ace-aac-syntax` 52/53（既有 `aac1046_corpus_text` 墙钟门 8.26s）；`aac1050_mir` 串行 66/66；`semantic_conformance` 串行 78/78。**T-07 余项**：compile-time 成功行 15 行需要 CT 求值器（`#{ 40 + 2 }`、`#if true` 分支落位、`#for` 展开、`#is`/`#in`、`#add` 宏糖）——下一片；模板方法实例化（templates 26 行，含 `source.instances-argument-kind`）；V-04 的实例去重/约束/跨模块实例与 CT 服务回执。
  - **能力门控的编译期展开（`6c87f0b11b`，2026-12-01，T-07 二片）**：首片留下的三条“依赖能力”的行之所以无法判定，根因是 **caps 没有传到编译器**——caps 是用例定义的输入（AV oracle 即在其下编译），矩阵运行器却只把源码交给 worker。本片把 caps 作为输入管线接通，并据此实现展开与能力拒绝：(1) **caps 管线**——`ac_gen1` 把 AV 探针的 `caps` 写入 worker 请求（可选字段，空列表亦表示“已声明、无能力”）；worker 以 `AAC1147_CAPS`（换行分隔）+ `AAC1147_CAPS_STATED=1` 传给 compile exe；**未声明时保持遗留行为**（其它调用方不受影响）。(2) **能力拒绝**（`ct_bounds`）——声明了能力却缺 `ac.source.cte.scalar/v1` 而使用 `#` 构造 → resolve `source.cte.capability`（-78）；有 cte 但缺 `cte.meta.fields/v1` 而查 `ct_*` → `source.cte.meta-capability`（-79）。(3) **展开**（新增 `aac/semantics/ct_expand.at`，仅在授予 cte 能力时、于实例 pass 之前运行一轮，产出源码编辑后重解析）——`#{ expr }` 折叠为标量字面量（字面量、带符号字面量、算术/比较/布尔运算、**单 return 函数的调用**按形参环境递归求值，深度 64）；`#if <字面量>` 选支（保留选中臂的花括号内文本）；`#for i in a..b { 体 }` 在 ≤1024 次且体内不读循环变量时展开（连同其后的 `;`）；`#name(args)` 在有同名同 arity 函数时删去 `#` 成为普通调用语句。不满足条件的构造原样留给拒绝层与 deferred 上报。**矩阵 `cl-res89`**：129→**138 PASS**（+`real-cte-call`、`assembly-condition`、`macro-function-sugar`、`fold-list-element`、`fold-bool-condition`、`function-sugar-effects`、`fold-typed-i32`、`capability-revoked`、`metadata-without-capability`，均由 named_gap 转 PASS；其中 7 行经展开后跑出真实 PE 结果）/ 48 FAIL / 413 named_gap / **0 adapter_error**，PASS 丢失 0、无 named_gap→FAIL。能力组合探针：有 cte → 四种成功形出 MIR、六条边界照拒；有 cte 无 meta → `meta-capability`，有 meta → `metadata` 行保持 pending；声明但为空 → `source.cte.capability`；未声明 → 与改动前一致。判分器单元测试 15/15；`aac1050_mir` 串行 66/66；`semantic_conformance` 串行 78/78；固定组：`ace-aac-bridge`/`ace-aac`/`ace-aac-incremental` PASS，`ace-aac-gen1` 三跑两过（红的一次是既有 sweep 计时门），`ace-aac-syntax` 52/53（既有 `aac1046_corpus_text` 墙钟门 8.1s）；**`ace-aac-host` 22/22 全过但组门红（3/3）**——进程树 meter 报“退出后仍有后代存活”，残留进程是 MSVC 的 `vctip.exe`（host 组构建原生 exe 时由 `cl.exe`/`link.exe` 拉起的遥测进程，`cleanup_complete: True, remaining_active: 0`），属环境产物，与代码无关，记为具名环境项。**过程记录**：(a) 自举 lowering 的三条硬约束——列表操作数必须是整体局部读（`utf8_bytes(t).len()` 这类临时列表要先绑定局部）；同一列表不可同时作三个实参（生成 Rust 的 E0499）；函数内被移动的局部若在其后仍有可失败调用，会在错误分支里被再次释放（E0382）——故 CT 展开的结果表以**借用传参**交给新抽出的 `project_tail`，而不是赋值移动，且 `project_tail` 不再给形参赋值（`verify.immutable-write`）。(b) `cap_granted` 对空串做 `split` 会 `trap:TextIndex`，且 `&&` 不保证短路，遗留路径也会调到——须先判长度。(c) 多轮展开（嵌在被选臂内的构造）未做，语料无此形状。(d) 文本补丁凡含 `
` 转义一律用编辑工具而非 heredoc 内的 Python 替换，否则匹配不中且构建白跑（本片因此浪费两轮约 18 分钟）。**T-07 余项**：compile-time 成功行剩 6 行需更多求值面——`#{ same<int>(42) }`（泛型实例调用）、`#is`/`#in sys`、`#debug/#info/#warn/#error` 运行时日志流、`#{ ct_field_count(T) }` 元查询（需 meta 能力下的 CT 元服务）、`cte-and-ordinary-library`/`imported-record-metadata`/`field-query-uses-generic-instance`；`frame-budget`（无限递归 → `cte.resource/Frames`）需真求值或递归检测；templates 26 行（成员位模板方法实例化、`source.instances-argument-kind`）；V-04 的实例去重/约束/跨模块实例与 CT 服务回执。
- [ ] T-08 补跨调用效果与异步
  - owner_stage: work。前置 T-01，使用 T-05/T-06 的资源和闭包接缝进行组合检查。补异常清理、取消和任务生命周期。V-05。
- [ ] T-09 补已承诺的 FFI 入口
  - owner_stage: work。前置 T-01。按原 profile 的批准范围执行适用目标及 provider，用真实库和进程验证。V-06。
- [~] T-10 合并各批证据
  - owner_stage: work。接 T-03–T-09，复验组合与共享触面。把逐项 Gen1 及适用的同源证据交 1068 与 1143。V-07。
  - ◐ 2026-11-26：已跑与本轮触面相关的固定组与手工档——`ace-aac-syntax`（隔离 53/53）、`ace-aac-gen1`（隔离 20/20）、`ace-aac-bridge` PASS、`case-aac-gen1-language-parity` PASS、`ace-native`（23 红全部基线存量，含基面复核）、`ace-av-core`/`ace-native` 库单测、`aac1050_mir` 串行 66/66、全树 `gen-next` 通过、CL 矩阵定格 36/78/485/0。**未交**：T-05–T-09 语料批次的证据（该批未实施），以及向 1068/1143 的正式交接。
- [ ] T-11 独立复审
  - owner_stage: review。前置 T-10。核冻结证据、漏项、归属、规范增量与具名基线差额。AC-05。
- [ ] T-12 落地和交接
  - owner_stage: merge。前置 T-11。核正式身份，按实测更新 HIR 债务，归档并按守卫清理。AC-06。

## 9. 复审记录

- 2026-11-26 stage: work | plan_id: PLAN-1142 | plan_revision: r3 | worktree: D:/autostack/.wt/lang-1142/auto-lang | branch: plan-1142-dev | base_commit: a5eb5836f | code_commits: `78462696b`（print 全链）、`d2a5fb862`（规模预算）| dependency_revisions: PLAN-1141 archived、PLAN-1054 archived、PLAN-1068 T-16 在途 | task_ids: T-01、T-02（T-03/T-04 部分）| evidence: 下述四节 + `D:/autostack/plan-artifacts/plan-1142/`（保留 prep/gen1-r1、prep/gen1-print14、prep/gen1-final、prep/native-main1、prep/native-semantic-main1 —— 分别对应 cl-baseline-r2 / cl-print2 / cl-final2 与驱动预备的 tool_identity；cl-baseline-r2、cl-print1/2、cl-final1/2、samples、tools、probes、logs；t03/ 的 1 MB ABC 为可重建缓存；26 个被取代的中间制备目录已删除，1.9 GiB → 317 MiB）| blockers: T-03 残余两墙、T-04 残留形状 | next: work（继续 T-04 数组字面量等）→ review

### T-01/T-02 基线与台账

- 入口：`cargo test --offline -p auto-lang-core --lib test_cases::ac_gen1::tests::gen1_cl_matrix_replay -- --ignored --exact --nocapture`，env `AAC1054_CL_SUITE`（绝对）、`AAC1054_CL_OUT`（绝对）、`AAC1053_GEN1_DIR`、`ACE_AAC_COLLECTIONS_LIB`、`ACE_AAC_TEXT_LIB`。
- 基线复现（`cl-baseline-r2`，exit 0）：617 行 / required 599 / 34 PASS / 78 FAIL / 487 named_gap / 17 declared_skip / 1 no_pair / **0 adapter_error**，wall 159.87 s；suite SHA-256 `78c26d5e…`。与 1141 冻结台账逐项一致（工具身份因本轮重备而不同，属预期）。
- 归因工具：`tools/explain_gaps.py`（按跨度回读源码）与 `tools/summarize_receipt.py`（按状态/缺口族/用例聚合），只读。
- 原件身份：1054 材料全删，V-G1b 原样本不可恢复；交付独立同形样本并记形状差异（见 T-02）。**该差异使「同原预算」不可声称**，AC-01 的规模条款因此保持开放。

### T-04a print 全链（`78462696b`）

- 改动面 9 个文件：`aac/semantics/{binding,typecheck,types}.at`、`aac/hir/{core_ops,core_hir}.at`、`aac/mir/lower_base.at`、`av-core/src/mir_verify/mod.rs`、`collections-runtime/src/lib.rs`、`native/src/collections_lower.rs`、`aac-bridge/src/execution.rs`。
- 真实观测（`prep/gen1-print14`、`prep/gen1-scale4`，均经 `gen1-worker` 单请求）：`hi
`、`42
`、`A
`、`2
`、`v=42
`、`A
B
`，退出码分别为 0/0/0/0/42/42，且 `channel=value` 载荷等于真实退出码。
- 矩阵对照（`cl-print2` vs `cl-baseline-r2`）：PASS 34→36（新增 `av.parity.1079.text-nul-and-format`、`av.parity.1080.call-source-order`），named_gap 仍 485（74 行改换 gap_code），FAIL 78 不变，0 adapter_error，**PASS 行零回归**（逐行比对）。后续 `cl-final1`（含预算改动）复核同为 36/78/485/0。
- 逆向核对：`bind.unresolved` 99→32，`hir.unsupported` 35→69（前沿前移）。

### T-03 规模（`d2a5fb862`）

- 三堵墙实测（`t03/`）：
  1. 编译进程自记账：`A2X_RT_BUDGET` 固定 1<<25 → 59,546 B 样本 `trap:Budget`（0.2 s）；按 `bytes*1<<17` 派生后通过。
  2. 语义步数：驱动默认 1<<20 → `ERROR resource.semantic`；实测 1,000 行需 ≤2M、8,505 行需 6M–10M，按 `bytes*512` 派生后通过。
  3. ABC 产出：1,020,070 B（历史原样本 1,062,700 B），18–23 s。
- 残余（未闭，具名入 KNOWN-DEBT）：bridge `BUILD_BUDGET=5 s` 对该 ABC 的 COFF 产出不足（`bridge.deadline`，4.99 s，cleanup completed=true）；2x 输入在自举前端 `resource.source` 准入被拒（未进语义阶段）。
- **新的形状发现（重要）**：同一 bridge 在处理全树 S 的 617,789 B ABC 时 151 个 COFF 单元全部通过——说明 5 s 墙是**单单元体量**而不是 ABC 总量：本计划同形样本把 8,500 条语句压进一个函数（单单元），而真实程序按函数切分单元。后续复验优先改为「多函数同密度」形状；本轮按实际测量记录，不改写样本结论。
- **`aac1050_mir` 回归（串行车道）**：`cargo test --offline -p ace-aac-syntax-conformance --features aac-semantics --test aac1050_mir -- --test-threads=1`，驱动预备 `AAC1047_NATIVE_DIR=prep/native-semantic-feat1`（须带 `aac-semantics` 特征才与指纹匹配，否则 66 条全部报 "stale"）→ **66/66 PASS**，63.74 s。并发（默认线程数）下 3 条 `aac1068_t16/t17` 会互相干扰报 `assertion left == right`，隔离重跑逐条通过；这与 1068 记录的「语义车道 `--test-threads 1`」一致，按环境归因，不判红。
- **全树 S 单包（`gen-next`，V-G1d）**：以 `prep/gen1-final` 为父代对整棵 AAC 主体 S 重跑项目模式——**通过**：`compile_ms=146557`、ABC `617,789 B`、COFF 单元 151、子代 `aac1054-gen2.exe`（847,872 B）、`boot-exit=484349597`、退出 0；`gen2.manifest` 记录 ABC blake3 `b503e2e9…`、link-receipt `a133a6c4…`、runtime libraries `12b3183e…`。父代工具链为 `gen1-final`（tools `fe6dbbb1…` / compile `dfaa0175…` / driver `14ff856e…`）。

### T-05 结果面（`4a808c8f5`，2026-11-27）

- 触面：`aac/hir/{core_ops,core_records,core_hir}.at`、`aac/mir/{lower_base,verify_base,base_abc}.at`（6 文件、+309/−16），无 Rust crate 改动。
- **真实 PE（`prep/gen1-res15`，committed tree，`compiler_source_blake3=38fda18a…`）**：

  | 探针 | 源码形状 | 观测 | ABC blake3 |
  | --- | --- | --- | --- |
  | `res4` | `fn f() !int { return Ok(5) }` + `is r { Ok(n) -> { return n } Err(e) -> { return 0 } }`（无尾语句） | exit **5** | `7d19ec22…` |
  | `res5` | `f(0)` → `Err("zero")`，Err 臂 `{ return 3 }` | exit **3** | `fb911beb…` |
  | `resU` | `f(0)` → Err 臂 `{ print(e) }` | stdout `zero
`（字节 `[122,101,114,111,10]`），exit 0 | `93902b99…` |
  | `resU2` | `f(2)` → Ok 臂 `{ print(n) }` | stdout `10
`（字节 `[49,48,10]`），exit 0 | `216251f5…` |

  `res4`/`res5` 的 ABC 与中间制备 `prep/gen1-res14c` 逐字节相同（同一 blake3），说明结果面 lowering 在两次制备间未变。
- **矩阵（`cl-res2`，exit 0，wall 107.68 s）**：617 行 / required 599 / **47 PASS / 78 FAIL / 474 named_gap / 17 declared_skip / 1 no_pair / 0 adapter_error**；receipt SHA-256 `6cf3c37b…`、rows SHA-256 `9de2077d…`；`tool_identity` = tools `d9643f4e…`、compile `dcc75093…`、driver `78f5b5f5…`、`gen1_dir=prep/gen1-res15`。与 `cl-script1`（47/78/474/0）逐行比对：**PASS 零增零减**（`tools/compare_receipts.py`）。
- **固定组**：`aac1050_mir` 串行 **66/66**（49.83 s，`AAC1047_NATIVE_DIR=prep/native-semantic-res16`）；`ace-aac-syntax` 组内 **52/53**（`aac1046_corpus_text` 8.13 s 超其 8 s 门），**隔离重放 1/1 通过 6.59 s**（按 D-1141-01 负载抖动归因）；`ace-aac-gen1` **PASS**（20 执行，9.6 s，`prep/gen1-res15`）；`ace-aac-bridge` **PASS**。
- 说明：本批不动语料台账（Result 行还差 `.?` 传播与单语句臂），残留在 D-1142-08 与 T-05 记录中具名。
  - **`is` 的聚合臂形态（2026-11-27 `bdd581b3f`）**：语料里的单语句臂（`Ok(n) -> return n`、`Ok(n) -> print(n)`）走的是**另一套语法节点**——`lower_blocks` 只认 `is-stmt`，而这类源码解析成 `agg-is-stmt`/`agg-match-arm`/`agg-arm-rhs`（形状由临时 `AAC1047_SHAPE` 转储逐行确认：臂的模式与载荷在 `agg-arm-pat` 的 `pattern`/`payload` 字段，臂体在 `agg-arm-rhs` 的首子节点，scrutinee 被包在 `condition-expr` 里）。本批：放行 `agg-is-stmt`；`lower_result_match` 同时解析两种臂形状；scrutinee 经 `scrutinee_row` 取带 use 事实的行；`arm_block` 把聚合表达式臂降为**丢弃效果语句**（只放行 console print / platform call / list mutation / list remove，其余具名拒绝），`return` 臂降为带 `return_exit` 的单语句块；表达式查找统一走 `expr_pos`（与块前缀的丢弃调用路径一致，此前误把行号当表内位置导致 `trap:ListIndex`）。**真实 PE（`prep/gen1-res17`，clean tree）**：`is r { Ok(n) -> return n Err(e) -> return 0 }`（10/2）→ exit **5**；`is r { Ok(n) -> print(n) Err(e) -> print("zero!") }`（错误腿）→ stdout `"zero!
"`；块臂四例 ABC 与上一批逐字节相同（`7d19ec22…`/`fb911beb…`/`93902b99…`/`216251f5…`）。**矩阵 `cl-res4`**：47→**48 PASS**（+`av.parity.1083.result-fn-str-error`，正是 `Ok(n) -> return n` 那一行）/ 78 FAIL / 473 named_gap / 17 skip / 1 no_pair / **0 adapter_error**，PASS 零回归；receipt SHA-256 `b381aa3f…`、rows `5ab88235…`，`tool_identity` = tools `e0980ba0…`、compile `cde32374…`、driver `649ec939…`。**固定组**：`aac1050_mir` 串行 66/66（45.91 s，`prep/native-semantic-agg5`）、`ace-aac-syntax` **PASS 53/53**（11.47 s）、`ace-aac-gen1` **PASS**（20 执行，10.39 s）、`ace-aac-bridge` **PASS**。
  - **option 的聚合臂（2026-11-27 `40445dafa`）**：`lower_option_match` 改为与 Result 同等的两形状解析（返回码而非布尔，预算失败不再被报成「不支持的形状」；`arm_block` 的 `binding` 可为 -1，因 `None` 臂无载荷）。真实 PE（`prep/gen1-res19`）对 `?int`：`None` 腿 + 表达式臂 → stdout `none\n`；`Some(10)` 腿 + `return` 臂 → exit **10**；块/表达式混搭两例 → exit 10；此前全部结果探针 ABC 逐字节未变。矩阵 `cl-res5` 持平 **48 PASS** / 78 FAIL / 473 named_gap / **0 adapter_error**、PASS 零回归（语料里的 option 行还卡在别处），receipt SHA-256 `b48e3f2e…`；固定组 `aac1050_mir` 66/66、`ace-aac-syntax` / `ace-aac-gen1` / `ace-aac-bridge` PASS。过程记录：Gen1 重备与 MIR 回归并发会 OOM（第三次复现），该类重编译必须单实例。
  - **脚本的值位置与语句位置 `if`（2026-11-27 `6925a4e56`）**：AAC 此前完全没有值位置 `if`——`if true { 1 } else { 2 }` 作脚本尾值被 `script_tail` 拒，脚本里更早的语句位置 `if` 被当未知语句。现在末尾的 `if` 链即脚本值（每个臂当作一个小 body、以末表达式为值 `lower_blocks`，两臂都返回脚本值；`else if` 臂嵌一层），更早的 `if` 按普通语句降进入口 body。真实 PE（`prep/gen1-res20`）：`if true {1} else {2}` → exit 1；带 `print` 的臂 → `I won!\n` + exit 7；无 else 的语句 `if` → `big\n` + 尾值 41；else 腿 → `small\n` + 5。**矩阵 `cl-res7`**：48→**51 PASS**（+`legacy.04_control_flow.001_if_true/002_if_false/007_asn_upper`）/ 78 FAIL / 470 named_gap / **0 adapter_error**，PASS 零回归；receipt SHA-256 `e840886f…`。固定组：`aac1050_mir` 66/66、`ace-aac-syntax`/`ace-aac-gen1`/`ace-aac-bridge` PASS。
    - **随之暴露并具名的车道边界（D-1142-09）**：`004_if_with_bool` 的脚本是文本值，编译通过后在桥接处被 `mir.entry-sig` 拒——Gen1 原生车道的启动包装只收零参 i32 族入口，owned 文本不跨入口。矩阵适配器此前只把资源型失败命名为 gap，这一行于是成了无主 `adapter_error`（`cl-res6`，exit 101）；按同一先例把 `mir.entry-sig` / `bridge.native-entry` 命名为 `gen1.entry-result`（owner PLAN-1142，仍是 gap、不是 PASS）。纯文本字面量脚本 `"done"` 走同一链路同样失败，属存量潜在缺口。
    - **同族未开**：`else if` 链在**函数体**里本就不支持（`fn main() int { if false {1} else if ... }` → `hir.unsupported`，存量）；脚本的 else-if 臂因复用同一嵌套已可用。
  - **脚本顶层 `is` 的三层缺口（2026-11-27 `cad4aa986`）**：逐层实测后是三件独立的事，均已闭：
    1. **定型**：报 `type.unresolved` 的并非 `is`，而是函数**尾表达式里的构造**——`Ok(..)`/`Err(..)` 只能从期望类型取车道（`choices.at` 的 `expected_type` 只认初始化器与 `return` 两种上下文），`fn f() !int { if c { return Err(e) } Ok(10) }` 的尾部 `Ok(10)` 永远未定型。补上尾表达式上下文（本文件内实现 `body_tail`，因 `choices` 与 `typecheck` 互引会被拒为 `source.module-cycle`）。
    2. **无尾值脚本**：只打印、无尾值的程序此前整体被 `script_tail` 拒。现在 `is` 语句与更早的丢弃效果是普通语句，以它们结尾的程序入口返回 0（unit 尾表达式也按无值处理）；脚本入口 body 对语句位置的 `is` 走与函数体相同的 option/result 降低，并排空排队的臂块。
    3. **原生后端边界**：`011_as_float_to_int`（`print(x.as(float).as(int))`）越过脚本层后在原生后端失败（`mn.backend.lowering`：Verifier errors）。函数内同形（`let x = 3; print(x.as(float).as(int))`）同样失败，**是存量原生缺口**，只是此前被更早的拒绝挡住；错误文本来自外部 mn 工具链，本仓拿不到细节。矩阵适配器把它命名为 `gen1.native-backend`（owner PLAN-1142，仍是 gap）。`let x = 3; print(x.as(int))` 与「转换结果作返回值」都正常，失败面在「转换结果进 `text_display`」。
    **真实 PE（`prep/gen1-res21`）**：`print("hi")`（无尾值）→ `hi\n` + exit 0；脚本 `var r = pick(2)` + `is r { Ok(n) -> print(n) .. }` → `10\n`；`print("a")` + 尾值 1 → `a\n` + exit 1；此前全部探针 ABC 逐字节未变。**矩阵 `cl-res9`**：持平 **51 PASS** / 78 FAIL / 470 named_gap / **0 adapter_error**（`cl-res8` 在命名前为 1 条 adapter_error、exit 101），PASS 零回归；receipt SHA-256 `12603ba3…`。固定组：`aac1050_mir` 66/66、`ace-aac-syntax`/`ace-aac-gen1`/`ace-aac-bridge` PASS。**语料未动的原因**：`020_result_propagate` 还差 `.?` 传播，且其顶层 `let result = chain()` 是 **Result 车道的模块全局**——全局初始化器只支持 int/bool 车道（`lower_global_initializers`），见 D-1142-10。
  - **函数内 `.?` 传播（2026-11-27 `90506359e`）**：`let a = x.?`（`x` 是 option/result 局部）降到「`if guard(x) then 空块 else 返回 None/Err`，随后在同一语句列表里 `a = project(x)`」。守卫事实沿唯一活边流到汇合点，投影不需要 gate 块；初始化语句留在本块，其后的读仍是「先初始化后读」。外层函数必须是同族（否则具名拒绝）；接收者非局部（`f(b).?`）仍具名拒绝；每个表达式行只认领一次（守卫读接收者、投影读第二行、Err 载荷读第三行，合成行占 `9*rows` 段，直接索引扩到 6 槽）。定型侧：裸 `.?` 取载荷车道（此前只认 `.?(fallback)`）。**真实 PE（`prep/gen1-res22`）**：Result Ok 腿 exit **3**、Err 腿传播后 exit **7**；Option Some 腿 exit **3**、None 腿 exit **9**；负控两条（异族函数、非局部接收者）仍 `hir.unsupported`；既有全部探针 ABC 逐字节未变。**矩阵 `cl-res10`**：持平 **51 PASS** / 78 FAIL / 470 named_gap / **0 adapter_error**，PASS 零回归；receipt SHA-256 `54807e60…`。固定组：`aac1050_mir` 66/66、`ace-aac-syntax`/`ace-aac-gen1`/`ace-aac-bridge` PASS。**语料未动的原因**：`020_result_propagate` 的 `let a = try_parse("hello").?` 接收者是**调用**而非局部，且其顶层 `let result = chain()` 是 Result 全局（D-1142-10）。
  - **`.?` 的调用接收者形态（2026-11-27 `ab3d77c7b`）**：`let a = f(b).?`。真实形状是 `expr > postfix > [call, postfix-tail > postfix-step > dotquestion]`（临时形状转储确认）。两层：定型上被 `postfix` 包装的调用与外层互相等车道（都是 0），只对「单步裸 `.?` 的调用」放行直接取被调函数签名（`bare_propagate_call`）；HIR 上调用结果先落私有临时（按丢弃调用先例登记 locals），再走与局部形态相同的「分支 + 初始化」，合成行按语句位置分配（一函数可多次传播）。**真实 PE（`prep/gen1-res24`）**：`q7`（语料形链式 `parse(2).?` + `parse(3).?`）→ exit **5**；`q8`（第二次调用走 Err 腿）→ 传播到 main → exit **7**；负控不变；既有探针 ABC 未变。**回归教训**：第一版回退对所有带后缀的调用生效，`cl-res11` 丢 2 个 PASS（`av.parity.1122.checked-u64`、`narrow-overflow`，均变 `type.argument`）；收窄后 `cl-res12` 回到 **51 PASS** / 78 FAIL / 470 named_gap / 0 adapter_error、零丢失，receipt SHA-256 `36fee3de…`。固定组：`aac1050_mir` 66/66、`ace-aac-syntax`/`ace-aac-gen1`/`ace-aac-bridge` PASS。
  - **字面量臂的 `is`（2026-11-27 `b41ca2f52`）**：`is n { 1 -> ..; 2 -> ..; else -> .. }`（int/bool 局部）降为 else 链分支——每臂的测试（`n == <字面量>`，bool 用 true/false 关键字）在各自的链块里，then 边是臂体、else 边是下一链块，末尾 `else` 臂是最内层的 else 目标；不在末尾的通配臂具名拒绝；臂体复用 `arm_block`，块式与单语句式都可用。被匹配者已登记的那次读由第一臂认领、后续臂各再读一次（表达式行只认领一次——HIR 文本转储直接显示了那次未认领的 `read_local`）。合成行分带：传播站点 `20*rows + 6*stmt`、字面量臂 `40*rows + 8*stmt + 3*arm`、链块 `12*rows`，直接索引扩到 `64*rows + 8`。**真实 PE（`prep/gen1-res25`）**：`n = 3` 命中第三臂 → `three\\n`；bool 两臂 → `2*10 + 1 = 21`；无臂命中 → 落到后续语句 exit 0。所有臂都 `return` 之后的语句按语言规则是不可达（仍具名拒绝，与 `resA` 同理）。**矩阵 `cl-res13`**：51→**53 PASS**（+`av.parity.1083.statement-fallthrough`、`exhaustiveness-else`）/ 78 FAIL / 468 named_gap / **0 adapter_error**，PASS 零回归；receipt SHA-256 `2c5525aa…`。固定组：`aac1050_mir` 66/66、`ace-aac-syntax`/`ace-aac-gen1`/`ace-aac-bridge` PASS。
  - **同族仍未开（具名）**：`.?` 的脚本位置传播
  - **脚本入口的字面量臂与值位置 `is`（2026-11-27 `a9a1d19a9`）**：脚本入口 body 在 option/result 之后落到字面量臂匹配；AAC 没有独立的尾表达式 `is` 节点——末尾的 `agg-is-stmt` 若所有臂的右值都是裸表达式，它就是函数的值；`return is c { .. }` 则经四层透明包装到达 `is-expr`。两者都经 `lower_is_value`：每个臂是一个「返回自己值」的块，臂间 else 链，整个 `is` 产出命中臂的值；`literal_arm` 与语句形共用。**真实 PE（`prep/gen1-res27`）**：脚本 `n = 2` → `two
`、夹在打印间 → `start
two
end
`；`check(1)+check(3)+check(9)`（`return is`）→ exit **40**；尾位置 `is` 的 `check(1)*100 + check(9)` → exit **1000**。**矩阵**：`cl-res14`（仅接脚本入口）持平 53；`cl-res15` 53→**55 PASS**（+`av.parity.1083.int-literal-arms`、`fn-tail-is-value`）/ 78 FAIL / 466 named_gap / **0 adapter_error**，PASS 零回归；receipt SHA-256 `60c6b8f6…`。固定组：`aac1050_mir` 66/66、`ace-aac-syntax`/`ace-aac-gen1`/`ace-aac-bridge` PASS。
  - **或模式臂（2026-11-27 `8e042d409`）**：`is n { 1 | 2 | 3 -> body; else -> other }`。`arm_tests` 收集一臂的全部测试（头模式与每个 `agg-or-arm-tail` 备选），测试仍 else 链，但**每个测试各有自己的 then 边**：首测试拥有臂体，后续测试各取一份副本；副本只对字面量形态可做（字面量操作数的丢弃效果、返回字面量、值位置字面量——表达式行只认领一次），其余具名拒绝；带备选的通配臂或不在末尾的通配臂拒绝。**真实 PE（`prep/gen1-res30`）**：`n = 2` → `small
`，`n = 7` → `other
`（脚本与函数内各一）；值位置 `rate(2) + rate(4)*100 + rate(9)*10000` → exit **5020**；既有探针 ABC 未变。**账面如实记**：`cl-res17` 为 **55 PASS**（零丢失）/ **80 FAIL** / 464 named_gap / 0 adapter_error——`legacy.04_control_flow.008/009` 现在能编译并输出正确结果，但从 named_gap 变为 **FAIL**：语料期望 `unit` 通道，而本车道的入口返回整数（程序无值，入口返回 0）。**Unit 入口的尝试已撤回**：av-core 要求返回槽被写过，且本车道启动包装只收 i32 族入口——与 D-1142-09 是同一条边界。过程中两次自纠：直接索引一度扩到 `140*rows`，光预填就吃掉 `av.parity.1122.checked-u64` 的语义步数预算（丢 1 PASS，已恢复到 `64*rows`）；`||` 合并条件在 AAC 的 MIR 里依赖惰性展开索引，不可用。固定组：`aac1050_mir` 66/66、`ace-aac-gen1`/`ace-aac-bridge` PASS、`ace-aac-syntax` 52/53（`aac1046_corpus_text` 8 s 墙钟门，隔离 6.16 s 通过）。
  - **数组字面量（2026-11-27 `800131231`）**：`let xs = [a, b, ..]` 按 §5 的施工分析在**语句层**展开成显式构造已有的形状——`initialize(xs, list_new)` + 每元素一条 `eval(list_push)`（源码顺序）。形状转储确认：`array-lit > array-elems` 的**首个元素本身就是 `expr`**，后续元素各自包在 `array-elem-tail` 里（第一版在此误判，靠给助手函数的拒绝点打不同诊断码定位）。元素须是已降低的表达式；超过 10 个元素具名拒绝（每元素 2 个合成行，落在按语句分配的带内）。绑定之后的下标读与 `.len()` 走既有列表路径，未改。**真实 PE（`prep/gen1-res31`）**：语料形状检查 → exit 1；`[19, 20]` 的 `xs[0] + xs[1]` → exit 39；计算元素 `(xs[0] + 1) * 10 + 5` → exit 205；`[n, n * 2]` → exit 9；`[19, 20]` 的 ABC 与显式 `List.new()` + `push` **逐字节相同**（467 B）。**矩阵 `cl-res18`**：55→**61 PASS**（+`av.parity.1082.{bounds-endpoints, bounds-trap-oob, bounds-trap-negative, array-literal-shape, negative-index-positive-face}`、`av.parity.1094.native-len-unchanged`；其中 2 行由 FAIL 直接转 PASS）/ **78 FAIL** / 460 named_gap / **0 adapter_error**，PASS 零回归；receipt SHA-256 `78fe8464…`。固定组：`aac1050_mir` 66/66、`ace-aac-gen1`/`ace-aac-bridge` PASS、`ace-aac-syntax` 52/53（8 s 墙钟门，隔离 5.98 s 通过）。**同族未开**：空数组 `[]` 在定型阶段 `type.unresolved`；下标赋值 `xs[i] = v` 与复合赋值未降低；顶层数组绑定是 list 车道的模块全局（D-1142-10）。
  - **下标赋值与复合赋值（2026-11-27 `d5abe18f6`）**：`xs[i] = v`、`a op= v`、`xs[i] op= v`（op ∈ `+ - * /`）统一降为「读-合并-写回」：列表元素走 `list_set` 效果，标量走对合并值的普通赋值。两层：绑定此前只给 `assign-stmt` 的写目标名解析使用事实，这两种语句的写目标 `uses = -1`——扩展后同享可变性规则（`let` 位置以 `bind.immutable` 拒绝）；HIR 的 `lower_place_write` 处理两种语句形态（`index-assign-stmt` 是纯下标写；`place-assign-stmt` 取零或一个索引步，字段步与更长链具名拒绝，`<op>-assign > <op> =` 给出合并算子）。表达式行只认领一次：写侧认领名字已登记的那次读，复合下标写的元素读取另取一次读，下标的第二次使用取字面量副本（否则拒绝）。该分支须排在「丢弃调用」的提前返回之前——此前两种语句正是被它吞掉。**真实 PE（`prep/gen1-res32`）**：`xs[0] = 7` 后求和 → exit 27；`a += 1` → exit 2；`xs[1] = xs[1] + 2` → exit 22；语料形 `xs[0] += 1` + `xs[1] = xs[1] + 2` → exit **42**；`-=` `*=` `/=` 连用 → exit 855；两条不可变负控仍 `bind.immutable`。**矩阵 `cl-res19`**：61→**62 PASS**（+`av.parity.1082.bracket-read-write`）/ 78 FAIL / 459 named_gap / **0 adapter_error**，PASS 零回归；receipt SHA-256 `ef4e9e0c…`。`compound-statement-family` 未翻：它是无返回值的 `fn main() { .. }`，卡在 Unit 入口（D-1142-09）。固定组：`aac1050_mir` 66/66、`ace-aac-gen1`/`ace-aac-bridge` PASS、`ace-aac-syntax` 52/53（8 s 墙钟门，隔离 5.67 s 通过）。
  - **枚举值即判别值（2026-11-27 `4aa6e8ab7`）**：枚举声明此前作为源项目被整体拒绝。现在 `enum-item` 被接纳，成员是无槽声明；定型之后把枚举自身名义车道上的每个表达式**重标为整数车道**（`retag_enum_lanes`），HIR/MIR 因此不需要自己的枚举表示：值 = 判别值（显式 `= n` 或臂序号），模式臂与判别值比较。`Enum.Member` 取值登记为常量（限定名无使用事实时按名字找声明）；限定模式臂 `Color.Red` 是判别值测试（编码为 ≤ −1000，在比较**之前**发出常量——操作数必须先于使用它的表达式），`_` 是通配；判别值测试算测试而非通配（第一版把一切负数当通配，用编号诊断定位）。模式里的成员名/绑定名不再登记为值读；unit 车道的效果臂留在语句位置。定型侧允许枚举值填入整数位置。**真实 PE（`prep/gen1-res34`）**：`Color.Red` → exit 1；`Shape.Point -> return 5` → exit 5；隐式判别值的 `Light.Green` 命中第二臂 → `green
`；`_` 臂 → `other
`；值位置的隐式判别值 → exit 1。**矩阵 `cl-res20`**：62→**63 PASS**（+`av.parity.1083.scalar-enum-value`）/ 78 FAIL / 458 named_gap / **0 adapter_error**，PASS 零回归；receipt SHA-256 `8244e4e5…`。固定组：`aac1050_mir` 66/66、`ace-aac-gen1`/`ace-aac-bridge` PASS、`ace-aac-syntax` 52/53（8 s 墙钟门，隔离 5.91 s 通过）。**同族未开（具名）**：枚举成员直接作 `is` 的被匹配者（`is Light.Green { .. }`，即 `wildcard-arm` 行）在该位置未登记为值；带载荷的臂、guard 臂未做；枚举与整数在普通表达式里比较仍被定型拒绝（`type.operator`）。
  - **同族仍未开（具名）**：脚本位置的传播（脚本无「外层函数」可返回，语义是错误退出）；`legacy.16_option_result.007/008/009/010/011/012/020` 仍卡在这两处与 D-1142-10；Result/Option 车道的模块全局（D-1142-10）；`is` 的字面量臂在函数内、脚本入口与值位置均已闭（`b41ca2f52`、`a9a1d19a9`）；或模式在函数内、脚本入口与值位置均已闭（`8e042d409`；`008/009` 现卡在入口通道合同，见 D-1142-09）。负数字面量臂、guard 臂、枚举模式（`Shape.Point`、`_`）仍具名拒绝；`006_is_stmt` 的期望是定型阶段的 `source.pattern-nonexhaustive`，属定型诊断对齐，不是降低。

### T-05 聚合臂（`bdd581b3f`，2026-11-27）

- 触面：`aac/hir/core_hir.at`（+55/−14）。
- **形状证据**：临时 `AAC1047_SHAPE` 转储（已回退，未入库）逐行给出 `is` 两套节点的字段归属——`agg-is-stmt` → `agg-match-arm` → `agg-arm-pat{pattern,payload}` + `agg-arm-rhs{block|expr|assign-stmt|return-stmt}`，scrutinee 为 `condition-expr`。
- **真实 PE（`prep/gen1-res17`，clean tree）**：

  | 探针 | 形状 | 观测 | ABC blake3 |
  | --- | --- | --- | --- |
  | `resS` | `Ok(n) -> print(n)` / `Err(e) -> print("zero!")`（聚合表达式臂） | stdout `zero!
`，exit 0 | `d7f0dc1b…` |
  | `res1` | `Ok(n) -> return n` / `Err(e) -> return 0`（聚合 return 臂） | exit **5** | `279e7d49…` |
  | `resO` | option 的聚合臂（`Some(n) -> print(n)`） | 仍 `hir.shape`（未开，留 D-1142-08） | — |
  | `res4`/`res5`/`resU`/`resU2` | 块臂四例 | 与上一批一致（5 / 3 / `zero
` / `10
`），ABC 逐字节相同 | `7d19ec22…`/`fb911beb…`/`93902b99…`/`216251f5…` |

- **矩阵（`cl-res4`，exit 0，wall 117.27 s）**：617 行 / required 599 / **48 PASS / 78 FAIL / 473 named_gap / 17 skip / 1 no_pair / 0 adapter_error**；+1 PASS = `av.parity.1083.result-fn-str-error`（`Ok(n) -> return n`，期望 exit 5），**PASS 零回归**；receipt `b381aa3f…`、rows `5ab88235…`。
- **固定组**：`aac1050_mir` **66/66**（45.91 s，`AAC1047_NATIVE_DIR=prep/native-semantic-agg5`）、`ace-aac-syntax` **PASS**（53 执行，11.47 s）、`ace-aac-gen1` **PASS**（20 执行，10.39 s）、`ace-aac-bridge` **PASS**。
- 过程教训：`aac-gen1` 的 compile-driver 指纹覆盖 `aac-syntax/semantic_driver.at`，因此准备期间改动该文件会让整组报 "preparation is stale"——最终证据一律在 clean tree 上重备（`gen1-res17` / `native-semantic-agg5`）复跑。

### T-05 option 聚合臂（`40445dafa`，2026-11-27）

- 触面：`aac/hir/core_hir.at`。
- 真实 PE（`prep/gen1-res19`）：`resO`（`f(0)`→None，`Some(n) -> print(n)` / `None -> print("none")`）→ `none\n`；`resO2`（`f(2)`，`Some(n) -> return n` / `None -> return 0`）→ exit 10；`resO3`/`resO4`（块与表达式臂混搭）→ exit 10。结果面六例 ABC 与 `cl-res4` 批逐字节相同。
- 矩阵 `cl-res5`（exit 0，104.15 s）：48 PASS / 78 FAIL / 473 named_gap / 17 skip / 1 no_pair / 0 adapter_error，零 PASS 变动；receipt `b48e3f2e…`、rows `fd640683…`，tools `e0980ba0…`、compile `bf52a525…`、driver `77908e76…`。
- 固定组：`aac1050_mir` 66/66（60.55 s，`prep/native-opt2`）；`ace-aac-syntax`、`ace-aac-gen1`、`ace-aac-bridge` PASS。

### T-05 脚本 `if`（`6925a4e56`，2026-11-27）

- 触面：`aac/hir/core_hir.at`、`crates/auto-lang-core/src/test_cases/ac_gen1.rs`（矩阵适配器命名 `gen1.entry-result`）。
- 真实 PE（`prep/gen1-res20`）：`t1` → exit 1；`t3i` → `I won!\n` + exit 7；`t4i` → `big\n` + exit 41；`t7i` → `small\n` + exit 5。结果/option 面探针 ABC 逐字节未变（`resS d7f0dc1b…`、`res1 279e7d49…`、`resO 16df498f…`、`res4 7d19ec22…`）。
- 矩阵：`cl-res6`（适配器命名前）51 PASS / **1 adapter_error**（`004_if_with_bool`，exit 101，fail-closed 判红）→ `cl-res7`（命名后）**51 PASS / 78 FAIL / 470 named_gap / 17 skip / 1 no_pair / 0 adapter_error**，exit 0，101.23 s；receipt `e840886f…`、rows `c843a738…`，tools `a11b311b…`、compile `08a51b3c…`、driver `15ce6e06…`。
- 固定组：`aac1050_mir` 66/66（46.18 s，`prep/native-tail6`）；`ace-aac-syntax`、`ace-aac-gen1`、`ace-aac-bridge` PASS。

### T-05 脚本层 `is` 与无尾值程序（`cad4aa986`，2026-11-27）

- 触面：`aac/semantics/choices.at`、`aac/hir/core_hir.at`、`crates/auto-lang-core/src/test_cases/ac_gen1.rs`（命名 `gen1.native-backend`）。
- 真实 PE（`prep/gen1-res21`）：`v1` → `hi\n` + exit 0；`si3` → `10\n`；`p1` → `a\n` + exit 1；`r3`（函数尾构造）→ exit 1；既有结果/option/脚本 `if` 探针 ABC 均未变。
- 矩阵：`cl-res8`（命名前）51 PASS / **1 adapter_error**（`011_as_float_to_int`，exit 101）→ `cl-res9` **51 PASS / 78 FAIL / 470 named_gap / 17 skip / 1 no_pair / 0 adapter_error**，exit 0；receipt `12603ba3…`、rows `52569ca4…`。
- 固定组：`aac1050_mir` 66/66（42.07 s，`prep/native-vl8`）；`ace-aac-syntax`、`ace-aac-gen1`、`ace-aac-bridge` PASS。
- 过程记录：Auto 的 `||` **不短路**（`if (x < 0 || paged_get(t, x) ...)` 会先越界 trap），下标前必须单独守卫；Gen0 拒绝「循环后总有返回」之后的不可达 `return`，也拒绝 `else if`。

### T-05 函数内 `.?`（`90506359e`，2026-11-27）

- 触面：`aac/hir/core_hir.at`、`aac/semantics/typecheck.at`。
- 真实 PE（`prep/gen1-res22`）：`q1` → exit 3；`q2` → exit 7；`q3` → exit 3；`q4` → exit 9；`q5`/`q6`（负控）→ `hir.unsupported`；`resS`/`res1`/`resO`/`res4`/`resU`/`resU2`/`v1`/`si3` ABC 均未变。
- 矩阵 `cl-res10`（exit 0）：51 PASS / 78 FAIL / 470 named_gap / 17 skip / 1 no_pair / 0 adapter_error，零 PASS 变动；receipt `54807e60…`、rows `5cffda1c…`。
- 固定组：`aac1050_mir` 66/66（46.12 s，`prep/native-q2`）；`ace-aac-syntax`、`ace-aac-gen1`、`ace-aac-bridge` PASS。

### T-05 调用接收者 `.?`（`ab3d77c7b`，2026-11-27）

- 触面：`aac/hir/core_hir.at`、`aac/semantics/typecheck.at`。
- 真实 PE（`prep/gen1-res24`）：`q6` → exit 1；`q7` → exit 5；`q8` → exit 7；`q5`（负控）→ `hir.unsupported`；`q1`–`q4`、`resS`、`resO` ABC 未变。
- 矩阵：`cl-res11`（宽回退）**49 PASS / 79 FAIL**（−2，exit 0 但逐行比对判红）→ `cl-res12`（收窄后）**51 PASS / 78 FAIL / 470 named_gap / 17 skip / 1 no_pair / 0 adapter_error**，零 PASS 变动；receipt `36fee3de…`、rows `f2ea714f…`。
- 固定组：`aac1050_mir` 66/66（44.73 s，`prep/native-q13`）；`ace-aac-syntax`、`ace-aac-gen1`、`ace-aac-bridge` PASS。
- 过程记录：按跨度猜 AST 形状连错三次后才用形状转储定案；一次 Python 切片替换越界删掉了两个函数之间的大段代码，靠 `git checkout` + 单次重放恢复。 Gen1 重备仍须单实例。

### T-05 字面量臂 `is`（`b41ca2f52`，2026-11-27）

- 触面：`aac/hir/core_hir.at`。
- 真实 PE（`prep/gen1-res25`）：`m2` → `three\\n`；`m3` → exit 21；`m4` → exit 0；`q7`/`resS` ABC 未变。
- 矩阵 `cl-res13`（exit 0）：**53 PASS** / 78 FAIL / 468 named_gap / 17 skip / 1 no_pair / 0 adapter_error，+2 PASS，零丢失；receipt `2c5525aa…`、rows `2057ec7a…`。
- 固定组：`aac1050_mir` 66/66（45.06 s，`prep/native-s4`）；`ace-aac-syntax`、`ace-aac-gen1`、`ace-aac-bridge` PASS。

### T-05 脚本入口字面量臂与值位置 `is`（`a9a1d19a9`，2026-11-27）

- 触面：`aac/hir/core_hir.at`。
- 真实 PE（`prep/gen1-res27`）：`v2` → `two
`；`v3` → `start
two
end
`；`w1` → exit 40；`w2` → exit 1000；`m2`/`m3`/`si3`/`resS`/`q7` ABC 未变。
- 矩阵：`cl-res14` 持平 53 PASS；`cl-res15` **55 PASS** / 78 FAIL / 466 named_gap / 17 skip / 1 no_pair / 0 adapter_error，+2 PASS、零丢失；receipt `60c6b8f6…`、rows `cb65ba08…`。
- 固定组：`aac1050_mir` 66/66（41.52 s，`prep/native-w6`）；`ace-aac-syntax`、`ace-aac-gen1`、`ace-aac-bridge` PASS。

### T-05 或模式臂（`8e042d409`，2026-11-27）

- 触面：`aac/hir/core_hir.at`（Unit 入口的 HIR/MIR 尝试已全部撤回，未入提交）。
- 真实 PE（`prep/gen1-res30`）：`o1` → `small
`；`o2` → `other
`；`o3` → exit 5020；`o4` → `small
`；`w1`/`w2`/`v2`/`q7`/`resS` ABC 未变。
- 矩阵 `cl-res17`（exit 0）：55 PASS / **80 FAIL** / 464 named_gap / 17 skip / 1 no_pair / 0 adapter_error；相对 `cl-res15`：PASS 零丢失，`008/009` 由 named_gap 转 FAIL（`av_channel[channel] mismatch: expected "unit", actual "value"`）。中间态 `cl-res16`（索引 140*rows）为 54 PASS（−1 `checked-u64` → resource.semantic）。receipt `234a07cd…`、rows `89c0cf6b…`。
- 固定组：`aac1050_mir` 66/66（45.54 s，`prep/native-x20`）；`ace-aac-gen1`、`ace-aac-bridge` PASS；`ace-aac-syntax` 52/53（8 s 墙钟门，隔离 6.16 s 通过）。

### T-05 数组字面量（`800131231`，2026-11-27）

- 触面：`aac/hir/core_hir.at`（`lower_array_initializer`；`lower_block_prefix` 增 `records` 参数）。
- 真实 PE（`prep/gen1-res31`）：`a1` → exit 1；`a2` → exit 39；`a3` → exit 20；`a5` → exit 205；`a6` → exit 9；`a9` → exit 19；`a2` 与 `a10`（显式构造）同为 467 B ABC；`o1`/`q7`/`resS` ABC 未变。
- 矩阵 `cl-res18`（exit 0）：**61 PASS** / 78 FAIL / 460 named_gap / 17 skip / 1 no_pair / 0 adapter_error；+6 PASS（4 行来自 named_gap、2 行来自 FAIL），零丢失；receipt `78fe8464…`、rows `148928ab…`。
- 固定组：`aac1050_mir` 66/66（46.55 s，`prep/native-a3`）；`ace-aac-gen1`、`ace-aac-bridge` PASS；`ace-aac-syntax` 52/53（8 s 墙钟门，隔离 5.98 s 通过）。

### T-05 下标赋值与复合赋值（`d5abe18f6`，2026-11-27）

- 触面：`aac/hir/core_hir.at`、`aac/semantics/binding.at`。
- 真实 PE（`prep/gen1-res32`）：`c1` → exit 27；`c2` → exit 2；`c3` → exit 22；`c4` → exit 42；`c5` → exit 855；`c6`/`c7`（不可变负控）→ `bind.immutable`；`a1`/`a2`/`o1`/`q7`/`resS` ABC 未变。
- 矩阵 `cl-res19`（exit 0）：**62 PASS** / 78 FAIL / 459 named_gap / 17 skip / 1 no_pair / 0 adapter_error，+1 PASS、零丢失；receipt `ef4e9e0c…`、rows `df57240e…`。
- 固定组：`aac1050_mir` 66/66（47.99 s，`prep/native-c11`）；`ace-aac-gen1`、`ace-aac-bridge` PASS；`ace-aac-syntax` 52/53（8 s 墙钟门，隔离 5.67 s 通过）。
- 过程记录：三次「按出现次数断言再替换」的编辑脚本因计数不符整体未写入而未察觉（探针用的是旧驱动），改为不依赖计数的替换后才发现分支其实已生效；拒绝点改用不同诊断码经错误表报出后，才定位到绑定层的写目标缺口。

### T-05 枚举值（`4aa6e8ab7`，2026-11-27）

- 触面：`aac/hir/core_hir.at`、`aac/semantics/typecheck.at`。
- 真实 PE（`prep/gen1-res34`）：`e1` → exit 1；`e3` → exit 5；`e9` → `other
`；`e12` → `green
`；`e5` → exit 1；`e10` → exit 1；`a2`/`o1`/`q7`/`resS`/`m2` ABC 未变。
- 矩阵 `cl-res20`（exit 0）：**63 PASS** / 78 FAIL / 458 named_gap / 17 skip / 1 no_pair / 0 adapter_error，+1 PASS、零丢失；receipt `8244e4e5…`、rows `58ab56ac…`。
- 固定组：`aac1050_mir` 66/66（49.91 s，`prep/native-e13`）；`ace-aac-gen1`、`ace-aac-bridge` PASS；`ace-aac-syntax` 52/53（8 s 墙钟门，隔离 5.91 s 通过）。

### T-05 枚举成员直接作 `is` 被匹配者（`42d313960`，2026-11-27）

- 触面：`aac/hir/core_hir.at`（`is_value_position`、`lower_expressions`、`enum_value`、`scalar_scrutinee`、`lower_scalar_match`、`lower_is_value`）。
- 真实 PE（`prep/gen1-res35`）：`e_scrut1`（`is Light.Red`）→ exit 1；`e_scrut2`（`is Light.Green`）→ exit 2；`e_scrut3`（多臂常量被匹配者）→ exit 2；`e_scrut4`（打印臂）→ `other\n` + exit 0；`e_scrut5`（值位置）→ exit 2；`e_wild_int`（`fn main() int` 含 3 组 `is Light.*`）→ `red\nother\nother\n` + exit 0。
- 矩阵 `cl-res21`（exit 0，134.66 s）：**63 PASS** / 78 FAIL / 458 named_gap / 17 skip / 1 no_pair / **0 adapter_error**；receipt `013dd04a…`、rows `56cb733d…`；与 `cl-res20` 逐行比对 0 PASS losses、0 new PASS。说明：`av.parity.1083.wildcard-arm` 仍停在 `hir.unsupported 0 45..319`，原因是其 `fn main()` 返回 `unit`（`core_hir.at:2799` 拒绝 `!core_value_type`，属 `unit` 函数/入口边界，同 D-1142-09）。
- 固定组：`aac1050_mir` 串行 66/66（48.56 s，`prep/native-e15`）；`ace-aac-gen1` PASS；`ace-aac-bridge` PASS；`ace-aac-syntax` 52/53（`aac1046_corpus_text` 8.03 s 墙钟门，隔离重放 5.98 s 通过）。

### T-05 `else if` 链（`d3a5d255a`，2026-11-27）

- 触面：`aac/hir/core_hir.at`（`lower_blocks`、`lower_tail_if`）。
- 真实 PE（`prep/gen1-res36`）：`elif_tail1`（`if false { 1 } else if false { 2 } else { 3 }`）→ exit 3；`elif_tail2`（`else if true { 2 }`）→ exit 2；`elif1`（函数内 3 分支 `if / else if / else`，`f(false,false)*100 + f(false,true)*10 + f(true,false)`）→ exit 321。
- 矩阵 `cl-res22`（exit 0，138.46 s）：**64 PASS** / 78 FAIL / 457 named_gap / 17 skip / 1 no_pair / **0 adapter_error**；receipt `9555b180…`、rows `7613e87d…`；与 `cl-res21` 逐行比对 +1 PASS（`legacy.04_control_flow.003_if_else_if`，原 `hir.unsupported`）、0 PASS losses。
- 固定组：`aac1050_mir` 串行 66/66（47.39 s，`prep/native-elif1`）；`ace-aac-gen1` PASS；`ace-aac-bridge` PASS；`ace-aac-syntax` 52/53（`aac1046_corpus_text` 8.03 s 墙钟门，隔离重放 6.24 s 通过）。

### 负向诊断：三种实参拒绝的规范码与消息（`54f8b11c8`，2026-11-29，r6 第 3 条）

- **核实**（`av.parity.1080` 相邻负例）：缺参（必填形参未被覆盖）、重复命名实参（同槽位被填两次）、未知参数名（`named_slot` 找不到名字）是三种不同拒绝条件，同属 `source.argument` 族，消息各异；此前 binder 共用一个内部码 `bind.arguments`，三条 required 行因此只在诊断码上失配。位置/命名混用、超参、记录构造器的未知/重复/缺失字段是另外的语义，保持 `bind.arguments`。**不做判分器码名映射**（`source.argument` 在绑定与 Verify 两个阶段都出现，不能全局登记为 resolve）。
- **生产端**：`binding.at` 为三种条件各设一个原因码（`argument_missing` / `argument_duplicate` / `argument_unknown`），消息取自实际被调函数名、参数名、必填参数数（带默认值的不计）与实参数，经 `note` 出参只走直接调用路径（`bind_source` → `map_call` → `map_argument_slots`）；定型阶段的间接调用路径与构造器路径不变。`semantic_driver.at` 对这三种拒绝输出 `ERROR source.argument <位置> resolve <消息>`，其余报告格式不变；worker 原样传递。
- **判分器**（`ac_gen1.rs`）：`source.argument` 报告自带阶段与消息时按自带的比较，行阶段取自带值；其他形态继续按码识别。单测 15/15——自带阶段+码 → PASS；错阶段（verify）→ FAIL；要求的消息匹配 → PASS、不匹配 → FAIL；不带阶段的旧报告仍是 named gap。
- **验证**：矩阵 `cl-res49`/`cl-res50`：91→**94 PASS**（+`av.parity.1080.missing-call-argument`/`duplicate-named-arg`/`unknown-named-arg`）/ 73 FAIL / 432 named_gap / **0 adapter_error**，PASS 丢失 0。`semantic_conformance` 串行 **78/78**（三条消息逐字、默认参数计数、超参/混用/构造器三类负控）；`aac1050_mir` 串行 **66/66**；`ace-aac`、`ace-aac-bridge`、`ace-aac-gen1`、`ace-aac-host`、`ace-aac-incremental` PASS；`ace-aac-syntax` 52/53（既有红 `aac1046_corpus_text`）。
- **过程中被验证网拦下的错误**：第一版把构造器字段的未知/重复/缺失也改成了 `source.argument`，`aac1050_mir` 的 `aac1068_t17` 用例（65/66）拦下后收窄到函数调用。
- **发现（记入流程）**：`semantic_conformance` 与 `aac1050_mir` 两个目标不在任何固定组里——包是 `autotests = false` 且需显式 `--features aac-semantics`，只能单独串行跑；它们的驱动指纹是编译期内嵌的，源码改动后必须先重建 `prepare-native`（`cargo build --features aac-semantics -p ace-aac-syntax-conformance --bin prepare-native`）再重备，否则一律 `AAC native driver preparation is stale`。`regress.sh` 已包含这一步。

- 根因：函数体里嵌套声明的函数是 `nested-fn-stmt` 语句，声明循环已按独立定义降低它，但块的语句前缀（`lower_block_prefix`）把它当成未知语句，整段 `hir.unsupported`（`av.parity.1081.nested-fn-void`）。改法：语句前缀跳过 `nested-fn-stmt`。
- 真实 PE（`prep/gen1-nfn1`）：`n1`（语料原形：`fn main() { fn inner() { print("hi from inner") } inner() print("after") }`）→ stdout `hi from inner\nafter\n` + exit 0；`n2`（嵌套函数在一条 `if` 之后、带返回值）→ stdout `big\nmid\n` + exit 2；`n3`（嵌套 `fn twice`）→ exit 8。
- 矩阵 `cl-res48`：90→**91 PASS**（+`av.parity.1081.nested-fn-void`，原 `hir.unsupported`）/ 76 FAIL / 432 named_gap / **0 adapter_error**，逐行比对 PASS 丢失 0。
- 固定组（`prep/native-b21{,-semantic}`）：`ace-aac`、`ace-aac-bridge`、`ace-aac-gen1`、`ace-aac-host`、`ace-aac-incremental` PASS；`ace-aac-syntax` 52/53（既有红 `aac1046_corpus_text`，见 D-1142-13）。
- 过程记录（两次作废的回归，均非本改动）：第一次把运行时库路径写成 `/d/autostack/...`；第二次改回 `D:/` 仍 39 条 `adapter_error`，真因是 `experimental/ace/target/runtime-dev/` 下两个运行时库文件已不存在（07:49 该目录被重建，非本会话所动）——worker 的报错文案对「非绝对路径」与「文件不存在」是同一句，不能据文案归因。回归流程固化为 `plan-artifacts` 的 `tools/regress.sh`（先重建两个运行时库并核对存在，再跑矩阵、原生驱动重备、固定组 `--prepare-only` 与逐组串行）。

### T-05 非入口 `unit` 辅助函数与独立块语句（`28ac5878b`，2026-11-27）

- 触面：`aac/hir/core_hir.at`（`lower_expressions`、`lower_core`、`lower_blocks`、`script_tail`、脚本入口 body）。
- 真实 PE（`prep/gen1-res37`）：`simple_block`（`let a = 10; { let a = 20 }; a`）→ exit 10；`unit_helper3`（`fn bump(x int) { print(x) }` + `fn main() int`）→ stdout `42\n` + exit 0。
- 矩阵 `cl-res23`（exit 0，154.81 s）：**66 PASS** / 78 FAIL / 455 named_gap / 17 skip / 1 no_pair / **0 adapter_error**；receipt `4fa6646c…`、rows `7651a29c…`；与 `cl-res22` 逐行比对 +2 PASS（`legacy.03_variables.008_simple_block`、`av.parity.1085.module-global-once`，均原 `hir.unsupported`）、0 PASS losses。
- 固定组：`aac1050_mir` 串行 66/66（55.53 s，`prep/native-b3`）；`ace-aac-gen1` PASS；`ace-aac-bridge` PASS；`ace-aac-syntax` 52/53（`aac1046_corpus_text` 8.03 s 墙钟门，隔离重放 6.09 s 通过）。

### T-05 类型方法、隐式 `.field` 与方法调用（`f828dab83`，2026-11-27）

- 触面：`aac/hir/core_hir.at`（`enclosing_type_item`、`lower_postfix_chain`、`lower_expressions` 含 `leading-dot` 与实例方法 `self` 借用参数、`lower_core` 含 `method_decl` 与隐式 `self` 槽 0）、`experimental/ace/tests/aac-gen1/tests/gen1.rs`（移除已闭的 `av.parity.1080.pipe-method-and-field` 阻断项）。
- 真实 PE（`prep/gen1-res38`）：`method1`（`t.get()` + `.v`）→ exit 7；`pipe1`（`P(19) |> .add(20) |> .add(3)` + `q |> .v`）→ exit 42；`pipe2`（`t |> .get() - 1` 与 `10 - (t |> .get())`）→ exit 603。
- 矩阵 `cl-res25`（exit 0，155.95 s）：**68 PASS** / 78 FAIL / 453 named_gap / 17 skip / 1 no_pair / **0 adapter_error**；receipt `ec7b9c82…`、rows `80debba4…`；与 `cl-res23` 逐行比对 +2 PASS（`av.parity.1080.pipe-method-and-field`、`av.parity.1080.pipe-neighbor-binop`，均原 `hir.unsupported`）、0 PASS losses。（注：先前的 `cl-res24` 在 `bare-scalar-arm` 出现 1 次 8.13 s 编译超时抖动，`cl-res25` 重放已清零。）
- 固定组：`aac1050_mir` 串行 66/66（45.25 s，`prep/native-b4`）；`ace-aac-gen1` PASS（20/20，sweep 27 ran / 1 blocked）；`ace-aac-bridge` PASS；`ace-aac-syntax` 52/53（`aac1046_corpus_text` 8.03 s 墙钟门，隔离重放 6.26 s 通过）。

### T-05 `MirType::Unit` 入口（`c903b68ab`，2026-11-27）

- 触面：`aac/hir/core_hir.at`（允许 `is_entry_main` 使用 `unit_type()` 并保持 `def_lane = unit_type()` / `return_exit` 无值返回）、`aac/mir/base_abc.at`（`unit_types` 编码 tag `18` 并启用 closures profile 6）、`aac/mir/lower_base.at` & `verify_base.at`（`data_value` 纳管 `unit_type()`、无值 `return_exit` 分配临时单元槽，并补齐带资源记录元素 `list_get` 拒绝）、`crates/aac-bridge/src/execution.rs`（collections 车道允许 `MirType::Unit` 入口）、`crates/native/src/collections_layout.rs` & `collections_lower.rs`（`MirType::Unit` 布局与 `Terminator::Return` 跳过 move/share）、`crates/av-core/src/mir_verify/mod.rs`（collections 表面允许 `Str` 字段 `FieldGet` 至 `StrView`）、`tests/aac-gen1/src/lib.rs`（`AV_CLOSURES_PROFILE` 含 `MirType::Unit` 路由至 `Mode::NativeCollections`）。
- 真实 PE（`prep/gen1-res39e`）：`unit_main1`（`fn main() { print("hello") }`）→ `channel.kind == "unit"`、stdout `hello\n`、exit 0；`unit_script1`（脚本或模式打印）→ `channel.kind == "unit"`、stdout `small\n`、exit 0；`unit_enum_wild`（`av.parity.1083.wildcard-arm` 原文）→ `channel.kind == "unit"`、stdout `red\nother\nother\n`、exit 0。
- 矩阵 `cl-res27`（`prep/gen1-res39f`，exit 0，150.27 s）：617 行 / required 599 / **78 PASS** / 76 FAIL / 445 named_gap / 17 skip / 1 no_pair / **0 adapter_error**；receipt SHA-256 `f4d2e89a…`（`F4D2E89AAEA2DDDF8884978BFAF848B0D578F4D87AD35FD4663222B439655BBD`）、rows SHA-256 `793a9c87…`（`793A9C87602B64805154EA6AEBCBAAD9CD49C6D49B44843A5E4DE3F0194A3342`）；与 `cl-res25` 逐行比对 **+10 PASS**（`av.parity.1081.basic-ref`、`av.parity.1081.call-unchanged`、`av.parity.1081.pass-as-arg`、`av.parity.1082.compound-statement-family`、`av.parity.1083.bare-scalar-arm`、`av.parity.1083.str-field-record`、`av.parity.1083.wildcard-arm`、`legacy.04_control_flow.008_is_or_pattern`、`legacy.04_control_flow.009_is_or_groups`、`legacy.05_loops.005_loop_keyword`）、**0 PASS losses**。
- 固定组：`aac1050_mir` 串行 66/66（50.00 s，`prep/native-b5`）；`ace-aac-gen1` PASS；`ace-aac-bridge` PASS；`ace-aac-syntax` 52/53（`aac1046_corpus_text` 8.09 s 墙钟门，隔离重放 5.94 s 通过）；`ace-av-core --lib` 85/85（0.08 s）；`ace-native --lib` 18/18（3.30 s）。

### T-05 静态方法调用与构造器消歧（`29b0e2620`，2026-11-27）

- 触面：`aac/semantics/typecheck.at`（`record_constructor` 788–796 行：当 `call_postfix` 含成员步 `next_sibling(links, atom) >= 0` 时返回 `-1`，避免把 `P.new(5)` / `P.zero()` 等静态方法调用误判为记录构造器）。
- 真实 PE（`prep/gen1-res41`）：`b6_static`（`P.new(5) |> .add(3) |> .get()`）→ exit 8；`b6_static0`（`P.zero()`）→ exit 42；`b6_static3`（`let p = P.new(5); return p.v`）→ exit 5。
- 矩阵 `cl-res28`（`prep/gen1-res41`，exit 0，166.16 s）：617 行 / required 599 / **81 PASS** / 76 FAIL / 442 named_gap / 17 skip / 1 no_pair / **0 adapter_error**；receipt SHA-256 `0399e1ea…`（`0399E1EA73492BD1ADAC29E21E3B1CBCE03E75A2C5CFB999380A7D5BF7613456`）、rows SHA-256 `f59533bb…`（`F59533BB0D28EB57AE1B72FF985FB7194578A760F0DFCDD8010A845C1CB7E4CF`）；与 `cl-res27` 逐行比对 **+3 PASS**（`av.parity.1080.pipe-legacy-m10`、`av.parity.1083.positional-ctor-family`、`av.parity.1083.record-method-reads`）、**0 PASS losses**。
- 固定组：`aac1050_mir` 串行 66/66（49.64 s，`prep/native-b6`）；`ace-aac-gen1` PASS；`ace-aac-bridge` PASS；`ace-aac-syntax` 52/53（`aac1046_corpus_text` 8.10 s 墙钟门，隔离重放 6.18 s 通过）。

### T-05 `for-range-stmt`（`..` 与 `..=`，脚本与函数体）（`c79b00535`，2026-11-27）

- 触面：`aac/semantics/binding.at`（`for-range-stmt` 迭代绑定归属 `body` 作用域并按绑定名终点判可见性）、`aac/semantics/typecheck.at`（校验 `range-iter` 的 `start`/`end` 为 `integer_type()` 并推导循环变量为 `integer_type()`）、`aac/hir/core_hir.at`（`lower_for_range` 降低至合成局部索引/上界与 `loop_statement`/`if_statement` 循环，区分 `dotdot` `lt_i32` 与 `dotdoteq` `le_i32`，并在 `lower_blocks`、`lower_core` 脚本语句循环与 `script_tail` 三处接线）。
- 真实 PE（`prep/gen1-res42`）：`b7_range_excl`（脚本 `0..10` 求和）→ exit 45；`b7_range_incl`（脚本 `1..=10` 求和）→ exit 55；`b7_range_fn`（`fn main() int` 含 `1..=10` + `continue`/`break` + 空区间 `5..5`）→ exit 16。
- 矩阵 `cl-res29`（`prep/gen1-res42`，exit 0，152.01 s）：617 行 / required 599 / **83 PASS** / 76 FAIL / 440 named_gap / 17 skip / 1 no_pair / **0 adapter_error**；receipt SHA-256 `3992463b…`（`3992463B44DC65F0E58EFD56741FC3E1EBE6E404CC03F5067E3E2A5D5E6F4024`）、rows SHA-256 `576f6f2b…`（`576F6F2BC9AC0C397FEC1F51822EF9CC475CB74A3D2FC23550EE0C5C8AB419CE`）；与 `cl-res28` 逐行比对 **+2 PASS**（`legacy.05_loops.001_for_range`、`legacy.05_loops.002_range_inclusive`）、**0 PASS losses**。
- 固定组：`aac1050_mir` 串行 66/66（66.63 s，`prep/native-b7-semantic`）；`ace-aac-gen1` PASS；`ace-aac-bridge` PASS；`ace-aac-syntax` 52/53（`aac1046_corpus_text` 8.17 s 墙钟门，隔离重放 7.39 s 通过）。

### T-05 记录字段写与复合赋值（`path-assign-stmt` 与 `place-assign-stmt`，`6091ed0c1`，2026-11-27）

- 触面：`aac/semantics/binding.at`（`path-assign-stmt` 根标识符纳入 `write` 解析与可变性检查）、`aac/hir/core_ops.at`（新增 `field_set_op()` = 64）、`aac/mir/base_ir.at`（`field_set_instruction()` = 8 与 1/2 步路径编码辅助）、`aac/mir/lower_base.at` & `verify_base.at` & `base_abc.at`（降低、校验并编码 `OP_FIELD_SET = 0x08`）、`aac/hir/core_hir.at`（`lower_place_write` 支持 `p.x = v`、`o.inner.val = v` 与 `p.x op= v`，并在 `eval_result`、`verify`、`lower_core` 脚本循环与 `script_tail` 接线）。
- 真实 PE（`prep/gen1-res43`）：`b8_field_place`（`av.parity.1082.record-field-place` 原文：`p.x = 30; print(p.x); o.inner.val = 20; print(o.inner.val)`）→ `channel.kind == "unit"`、stdout `30\n20\n`、exit 0；`b8_field_compound`（`p.x += 5; p.y = p.y * 2`）→ exit 55。
- 矩阵 `cl-res31`（`prep/gen1-res43`，exit 0，128.92 s；先前的 `cl-res30` 出现 2 次 10 s 墙钟超时抖动，`cl-res31` 重放已清零）：617 行 / required 599 / **84 PASS** / 76 FAIL / 439 named_gap / 17 skip / 1 no_pair / **0 adapter_error**；receipt SHA-256 `77736f42…`（`77736F42715F3E5EC977A317F992E2A498FD6CD8EC263051B6034E8254D6EA49`）、rows SHA-256 `68106436…`（`6810643633CEAB0ED6DC0BFE60B655AAAD8704995214F962B0B9982B38EFA72D`）；与 `cl-res29` 逐行比对 **+1 PASS**（`av.parity.1082.record-field-place`）、**0 PASS losses**。
- 固定组：`aac1050_mir` 串行 66/66（46.84 s，`prep/native-b8-semantic`）；`ace-aac-gen1` PASS；`ace-aac-bridge` PASS；`ace-aac-syntax` PASS（53/53）。

### T-05 单载荷枚举值（构造、`is` 分支与 guard）（`ac6a1e5f7`，2026-11-28）

- 触面：`aac/hir/core_records.at`（`enum_marker()` = -6：每臂记臂号与载荷车道，unit 臂载荷为 0；仅「每臂至多一个值」的枚举进入该形态，纯 unit 枚举仍走判别值整数路径）、`aac/hir/core_ops.at`（pack/guard/project 三个 op 基值 200/300/400 + 臂号，`data` 一律放操作数表达式 id）、`aac/mir/{lower_base,verify_base,base_abc}.at`（映到既有 `VARIANT_*` 指令，线格式零新增 opcode；ABC 标记行 tag 14）、`aac/hir/core_hir.at`（`lower_enum_match`、`enum_arm_block`、`enum_clone_value`、`enum_clone_binding`，`retag_enum_lanes` 对单载荷枚举不再改记为整数）。
- 设计约束（均为 `verify` 的实测结论，非假设）：每个块恰一个前驱（`verify_blocks` 拒重复访问）、根块流必须恰为 return、表达式必须可达且只被认领一次、每个局部只能初始化一次。因此测试按 else 边串链，被匹配者自身的读表达式作第一个测试的操作数；最后一个臂是前一测试的 else 边（尾随 `else` 或无 guard 的末臂）；单臂覆盖整个枚举时 else 边是一个不可达 return（仅 unit/i32 结果可合成）。带 guard 的臂在自己的块内分支，guard 失败的那条路径把其后链**重新降低一份**（最多 3 个 guard，其后的臂必须是单语句体；`{ return v }` 这类单语句块先规范化为该语句），副本对模式绑定的读改为对被匹配者的重新投影。
- 真实 PE（`prep/gen1-res45` 单请求探针）：`b9_enum_named1`（`Shape.Circle(r) -> print(r)`）→ stdout `5\n`、exit 0；`b9_enum_wrap`（单臂 `Outer.Wrap(v) -> { return v }`）→ exit 42；`b9_enum_guard`（`Yes(v) if v > 100` / `Yes(v)` / `No`，v=42）→ exit 42；`b9_g1`（同前，v=140，guard 为真）→ exit 1；`b9_g2`（unit 臂 `Reg.No` + `else`）→ exit 7。
- 矩阵 `cl-res32`（`prep/gen1-res45`，exit 0，wall 135.12 s）：617 行 / required 599 / **89 PASS** / 76 FAIL / 434 named_gap / 17 skip / 1 no_pair / **0 adapter_error**；receipt SHA-256 `27d667a8…`（`27d667a86e6292fafd56b2e4923b79b26ee9e167e82ac63d37f7202262451141`）、rows SHA-256 `79849e51…`（`79849e511ba3ee4150c43fc5a989f2b0c13647cad17968ef23bb1431086ca307`）；与 `cl-res31` 按用例逐行比对 **+5 PASS**（`av.parity.1083.{single-named-payload,positional-tuple-payload,nested-is-shadowing,guard-arm,guard-not-evaluated}`，均原 `hir.unsupported` / `hir.shape`）、**0 PASS losses**；`av.parity.1083.float-payload` 从 `hir.unsupported` 前进到 `mir.type`。
- 固定组：`aac1050_mir` 串行 66/66（46.94 s，`prep/native-b9-semantic`）；`ace-aac-gen1` PASS；`ace-aac-bridge` PASS；`ace-aac-syntax` 并集内 52/53（`aac1046_corpus_text` 8.12 s 超其 8 s 门），**隔离重放通过**（5.73 s，D-1141-01 计时抖动，不判红不计 PASS）。
- **具名残余（未闭）**：(1) 臂体为赋值等非效果语句（`is r { E.A(v) -> { s = v * 3 }; .. }`）仍 `hir.shape`——语句形臂体只接受 return / 效果，与 option/result 匹配同一限制；(2) 纯 unit 枚举的多臂块体 `is`（`is c { Color.Red -> { return 1 }; .. }`）仍 `hir.shape`，停在标量匹配路径；(3) f32 载荷臂停在 `mir.type`；(4) guard 之后出现块体臂、或超过 3 个 guard 时拒绝；(5) 单臂覆盖整个枚举且 owner 结果非 unit/i32 时拒绝。
- **无绑定的载荷臂（`f9529b7c3`，2026-11-28）**：`is r { Reg.Yes -> { return 1 }; Reg.No -> { return 0 } }` 这类「点名载荷臂但不绑定其载荷」的形态原先被 `lower_enum_match` 拒绝，现按无投影臂降低。真实 PE（`prep/gen1-res46`）：`b9_n1` → exit 1、`b9_n2`（unit 臂 + `else`）→ exit 3，其余七个枚举探针结果不变。矩阵 `cl-res33`（`prep/gen1-res46`，exit 0，wall 122.84 s）与 `cl-res32` 逐行一致：**89 PASS** / 76 FAIL / 434 named_gap / 17 skip / 1 no_pair / **0 adapter_error**（语料无该形态的独立行）。固定组（同一提交、重备的原生驱动 `prep/native-b10{,-semantic}`）：`aac1050_mir` 串行 66/66（50.70 s）；`ace-aac-gen1` PASS；`ace-aac-bridge` PASS；`ace-aac-syntax` 52/53（`aac1046_corpus_text` 8.15 s 超门，隔离 5.98 s 通过）。
- **方法内隐式 self 字段写 `.f = v`（未提交，记 D-1142-11）**：`self-place-assign-stmt` 的 HIR 降低已做到通过 `verify`（隐式 self 局部 `count*15+owner`、首字段取语句自身 `field`），但原生 lowering 在桥处拒绝 `mn.backend.lowering`：`slot 0 is not an aggregate (slot type 1)`；现有工具读不到该函数的 MIR 槽表，无法在合理代价内定因，已回退，保持原先的编译侧 `hir.unsupported` 拒绝。
- **脚本顶层文本绑定（未提交，记 D-1142-12）**：语料中约 10 行（`legacy.14_borrow` 的 view/move 族、`string-global-replacement`、`list-global`）同属一个形状——脚本顶层的 `let s = "hello"` 是 module cell 而非入口体局部，其字面量通道是文本视图。编译侧两处放行（视图字面量登记表达式、cell 通道放开 `text_view_type()`）后 HIR 通过 `verify`，但原生 cell 层只收 `bool` / `int`（`gen1-worker` 的 `admit_cells`、av-core 的 `global.type`），故未合入，保持编译侧 `hir.unsupported`。

### T-05 值位置 `if`（`let` 初值与 `return` 值）（`25c573aec`，2026-11-28）

- 触面：`aac/hir/core_hir.at`（`value_if_node`、`value_local`、`value_arm_block`、`lower_value_if`；`lower_block_prefix` 把 `if` 初值的 `let` 交回语句循环；`lower_blocks` 的 `let-stmt` 与 `return-stmt` 两处接线）。
- 源形：值位置的 `if` 是 `age-if-expr`（`cond` + `then`（单个表达式）+ 可选 `age-if-else`（单个表达式，或 `chain` 嵌套的 `else if`）），不是语句块形态。降低为：一个以该通道零值播种的可变结果局部，每个臂是一个单语句块（`assign(result, 臂表达式)`），调用方读取该局部（`let x` 再由它初始化 / `return` 以它为值）。臂保持惰性求值；无 `else` 臂拒绝。
- 真实 PE（`prep/gen1-res49` 单请求探针）：`i1`/`r8`（`let b = if a > 0 { 10 } else { 20 }`）→ exit 10；`i3`（`return if ..`）→ 10；`i4` → stdout `10
` + exit 10；`j1`（else 臂）→ 20；`j2`（`else if` 链）→ 30；`j4`（跨调用 `pick(5)*10 + pick(-5)`）→ 12；`j5`（bool 通道）→ 3；`i2`（语句形对照）→ 10；`b9_enum_guard` → 42（不变）。
- 过程中修掉的两处自伤：(1) `lower_value_if` 循环体内 `continue` 之后的结构在自举编译里降低出一个不可达块（`verify.block-structure`），改为 `if/else` 收尾；(2) bool 零值的种子表达式先于其操作数入表，被 `verify_binary` 的「操作数先于表达式」拒绝（`hir.reference`），改为操作数先入表。
- 矩阵 `cl-res34`（`prep/gen1-res49`，exit 0，wall 135.89 s）：与 `cl-res33` 计数一致——**89 PASS** / 76 FAIL / 434 named_gap / 17 skip / 1 no_pair / **0 adapter_error**（语料无该形态的独立行）。固定组（重备原生驱动 `prep/native-b11{,-semantic}`）：`aac1050_mir` 串行 66/66（46.44 s）；`ace-aac-gen1` PASS；`ace-aac-bridge` PASS；`ace-aac-syntax` 并集内 5 项计时超门（当时机器负载高），整文件单独重跑 **52/53**，唯一红 `aac1046_corpus_text` 单独重放通过（6.25 s，D-1141-01）。
- **具名残余（未闭）**：臂体为多语句（`if c { n = 7; 10 } else { 20 }`）→ `hir.unsupported`（语句块形态的值 `if` 未降）；脚本顶层的 `let b = if ..` → `hir.unsupported`（脚本的值 `if` 只支持作末尾语句）。

### 固定组并集（`f69ab377d`）

- `ace-aac-syntax`：并集内 52/53（`aac1046_corpus_text` 8.03 s 超其 8 s 门），**隔离重放 53/53 通过**（`aac1046_corpus_text` 6.53 s）。
- `ace-aac-gen1`：并集内 19/20（`gen1_corpus_sweep_ac_native_probes` 13.84 s 超其 10 s 门），**隔离重放 20/20 通过**（sweep 8.18 s，26 探针执行、0 失败、2 既登记 blocked）。
- `ace-aac-bridge`：PASS。`case-aac-gen1-language-parity`：PASS。
- `ace-native`：332 用例 / 309 passed / 19 skipped / **23 红全部为基线存量**——22 条 `sched_m2_1067`（D-1129-06）与 1 条 `console_out_native_1041::out01_ac_windows_pe_import_closure_includes_console_api`（`GetEnvironmentVariableA` 审计，**在 `a5eb5836f` 基面独立检出的 worktree 复跑同样失败**，记 D-1142-05）。`ace-native` 库内单测 18/18。
- 两个墙钟门（`aac1046_corpus_text`、`gen1_corpus_sweep_ac_native_probes`）的并集红均隔离通过，按已记 D-1141-01 并发负载抖动归因，不判本计划红、不计 PASS。
- `ace-av-core` 库内单测 85/85（含 `mir_verify` 的能力准入与未知能力拒绝用例）；`ace-native` 库内单测 18/18。`ace-av` 整组按每次计划的选择规则未跑（本轮 av-core 只向已知准入集追加一条 `platform.io.stdout`，无现有用例表达该收紧面）。

### 最终矩阵身份（`f69ab377d`）

- 入口与环境同 §9 T-01：`AAC1053_GEN1_DIR=D:/autostack/plan-artifacts/plan-1142/prep/gen1-final`。
- 结果：617 行 / required 599 / **36 PASS / 78 FAIL / 485 named_gap / 17 declared_skip / 1 no_pair / 0 adapter_error**，exit 0，wall 149.68 s。
- 身份：receipt SHA-256 `9789f9a0…`（508 KiB 级）、rows JSONL SHA-256 `2ec257cc…`；`tool_identity` = tools.manifest blake3 `fe6dbbb1…`、compile.manifest `dfaa0175…`、driver.manifest `14ff856e…`。

2026-11-26 r2 合并同一 AAC 编译链的实施范围，当前 0/12。HIR 规模工作进入 T-02/03，闭包、泛型与编译期工作进入 T-06/07，效果、异步与 FFI 进入 T-08/09。各批继续保留原样验证、负控及准入义务。

## 10. 待澄清事项

- 原 dense 输入可追溯身份已由 T-02 核定：**不可恢复**（1054 材料全删），本轮以独立同形样本替代并记录形状与成本差异；「同原预算」不再可声称，规模条款按 AC-01 partial 处理。
- 段级失效环节已由 T-01/T-03 实测：编译侧自记账两墙已修（`d2a5fb862`），原生构建预算与前端准入容量两墙仍开（D-1142-01/02）。
- 分派输入：`aac.pending-work/1` 的 205 行按 family 计为 effects 92 / foreign 55 / templates 32 / compile-time 26。按 §0 r5 逐行核首个失败阶段，1068 的 std/platform/project 范围按其已有任务交付。
- provider 可用范围（T-09）：按 §0 r5 对 FFI 行逐项核定原 target 与真实 provider，登记 AAC 接线、运行时、ABI 或 provider 的单一主责。
- 计时门观察：固定组并集内 `aac1046_corpus_text`（隔离 6.53 s / 并集 8.03 s 超 8 s 门）与 `gen1_corpus_sweep_ac_native_probes`（隔离 8.18 s / 并集 13.84 s 超 10 s 门）均隔离通过，属已记 D-1141-01 的并发负载抖动，不判本计划红也不计 PASS。
- 2026-11-27 用户裁定（已闭）：(1) 保留 `ac_gen1.rs` 中两处适配器命名（`gen1.entry-result` 与 `gen1.native-backend` 均记为 `PLAN-1142` 的 `named_gap`，维持矩阵 0 `adapter_error`）；(2) 入口通道不匹配的 3 行（`008`、`009`、`compound-statement-family`）保持 `FAIL`（不改适配器，待原生车道支持 `unit` 入口后直接翻 PASS）。
