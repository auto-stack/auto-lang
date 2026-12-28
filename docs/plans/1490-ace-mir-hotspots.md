---
plan_id: PLAN-1490
status: executing
plan_revision: 1
feature_name: ace-mir-hotspots
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-28
priority: P1
depends_on: [PLAN-1481]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: []
current_step: 3
total_steps: 6
---

# [PLAN-1490] Auto 中端 · 定位 Gen1 运行热点并筛选首条规则

## 0. 变更摘要

以 PLAN-1481 的同源验证集定位 Gen1 编译用户输入时的热点。把耗时和动态操作追溯到生成 Gen1 的 Auto 函数及受检 MIR，交给 1491 **至多一项**可证明、可复验的局部变换，也允许有证据地全部否决。本案不改写 MIR。

## 1. 目标

分清制备器、Gen1、Worker/Bridge、用户产物各自花费。对每类机会回答执行了多少次、哪些工作后端已消除、还能省多少、有哪些语义风险。将真实负载与放大单一现象的辅助样本分列。

## 2. 架构方案

复用 1481 的输入、清单、时钟和复跑入口。在同一份未改写的受检 MIR 上比较原配置与 1483 实测的 `speed + backtracking`。用真实执行件符号定位热函数，再从单元和块核对候选。计数、采样与无探针计时分轮，禁止把观测开销折算为收益。

## 3. 技术栈

Spark Linux ARM64，Rust 测试工具、Typed MIR、AArch64 ELF 符号及反汇编、可用的本机进程采样与运行库计数。所有实验在 auto-lang，RACE 保持产品默认，AACE 显式启用。

## 4. 需求分析与背景调查

- 依据[路线与分工](../design/strategy/v06-ace-performance-roadmap.md#order)、[中端专题 §1、3](../design/strategy/ace-middle-end-optimization.md)、[Design 43 §3.1](../design/43-ac-av-typed-mir-and-abc.md#ace-mir-clif)、[规范总览](../specs/overview.md)、[实例化](../specs/auto-ac/aac-instantiation-and-cte.md)及 [Gen1 服务边界](../specs/auto-ac/aac-service-boundary.md)。1481 交付后可先并行只读分析，1483 提供配置证据后才定案。共享接口归 1481、1482。
- `595d7013f1` 上的 `tests/aac-syntax/src/native.rs::semantic_modules` 嵌入 `aac/semantics/instances/instances_types.at`。`use_matches_suffix` 由模板导入匹配等路径调用，含多处 `.len()`。`tests/aac-syntax/semantic_driver.at` 以模板存在或显式实例条件进入 `expand_instances`，普通算术样本不保证命中。历史 [1449](../reports/plan-1449.md) 的批量时间不能给出此函数占比。
- `crates/lowering/src/hir_adapter.rs` 的 `text_view_operand` 和 `end_temp_views_since` 可形成 View → StrLen → BorrowEnd。集合投影还可能移出再插回。经 `crates/native/src/closures_lower.rs` 的受检调用，`crates/collections-runtime/src/lib.rs::mn_coll_str_len` 进入 `crates/text-runtime/src/lib.rs::ac_rt_text_scalars`，有 UTF-8 检查、错误和可选 `TEXT-SCALARS` 事件。源码重复尚不能证明可消除。

## 5. 详细设计

1. 新增独立调查入口 `tests/aac-gen1/examples/mir-hotspots.rs`，读取 1481 的冻结样本定义与本案复建的制备件，核源闭包、ELF 摘要、实际配置及 PID。共用 `tests/aac-gen1/examples/gen1-cycle.rs`（1481 拟建）的运行合同，不另建计时或缓存协议。只读采样可先行，正式计时独占同机窗口。若与 1482/1483 并行，T-04 前在本案原树同步含 1483 的已验主线，重建原始与候选配置，复核前期采样是否仍适用。若需额外受检单元观测，先与负责该入口的案串行，在测试路径取证，禁止修改公共校验器或产品默认。
2. 以 `crates/native/src/symbols.rs::function_symbol`、对象及链接符号对应函数和运行地址。按配置列热函数自身与子调用、运行库和未归因份额。再核原 MIR 块、槽、源码位置和最终指令。记录静态候选数、动态执行/可复用次数、分配与复制字节、总时间、热函数占比及证据精度。采样不能充作精确次数。必要时在隔离计数轮以等价结果证明观测有效，禁止复用计数件做计时或认证。
3. 分四类筛查。逐类保留至少一个具体命中或零命中依据、必要事实和不能证明的条件。

| 机会 | 首轮需排除的误判 |
|---|---|
| 重复计算或检查 | 同块同一未变值、前次成功且结果活跃。排除新别名、跨借用、陷阱位置变化及后端已消除的操作 |
| clone、share、move | 区分深复制、句柄共享和所有权转移。核最后使用、别名、释放、失败及预算，不能按方法名计价 |
| 临时对象、分配和复制 | 追到实际分配与字节，核逃逸、析构、可观察的资源错误。静态临时槽数单列 |
| 标量替换、逃逸分析、有界内联 | 估算机会、体积及依赖失效面。跨块、跨函数推理和通用 SSA 仅记录，不交首轮实施 |

4. 按[统一量法](../design/strategy/v06-ace-performance-roadmap.md#measure)预先冻结排序口径。在相同验证集上按可消除的实际工作占比估算节省上界，时间与分配分开排序，剔除重复归因，再扣分析与重验的预计成本。优先支持整轮改善、证据完整且风险低的同块机会。给出函数、输入、前提、拒绝条件、独立预期、反例、规则版本和回退动作。没有合法机会即可否决。缺失关键观测要记阻塞，不能当作零命中。
5. 合并时在[专题路线](../design/strategy/v06-ace-performance-roadmap.md#order)更新结论和 1491 前提。1492 复用负载与淘汰原因。保持 M6 服务、M7 自举、M8 工程及 M8.5 分工不变。

### 规范增量

无。仅交付测量与筛选证据，公开模式、制备件、运行语义和缓存契约均保持原样。

## 6. 测试设计

以下均待执行。按[制备指南](../guides/gen1-build-modes.md)和 1481 准备，显式构建 `--bin ace-aac-bridge`。T-01 拟提供 `cargo run --offline --locked --release -p ace-aac-gen1-conformance --example mir-hotspots -- --root "$P"`，`$P` 为本案登记目录，记录实际参数。work、review 选 `cargo t ace-aac-gen1`，若新增 native 观测补 `ace-native`。专项采样另列，不替代固定组。

| 验证 | 输入、入口及可区分结果 | 关联 |
|---|---|---|
| V-01 | 用 1481 的五例、`missing_name` 与真实消费者跑原始 Gen1。对照报告、ABC、AV、原生值和退出，拒绝例为 `bind.unresolved 0 23..35` 且无 ABC。调换两个配置的 ELF 或采样 PID 应被调查入口拒收 | AC-01 |
| V-02 | 以 `tests/aac-syntax/tests/semantic_conformance.rs` 的 `plan1252_t02a_f14_cross_module_same_short_name_and_body_import` 四模块为素材，按 `native.rs::run_instance_project` 的 app 包、清单与 worksheet 环境显式调用已准入 Gen1。核 `Box_bool`、`Box_i32` 与真实命中数，和无模板输入对照。原测试仅 Windows。Spark Worker 对合法 project 仍报 `gen1.scope.project`，多文件探针单列，不能代替 Worker | AC-01、AC-02 |
| V-03 | 固定次数的最小同块样本与跨写入、BorrowEnd、集合投影样本对照，核实际执行数与可复用数。空串、ASCII、“你好”标量 2 与字节 6、非 BMP 分列。丢失符号或追踪改变结果须标无效 | AC-02 |
| V-04 | 原配置与 1483 的 speed 逐点比对同 MIR 和发射对象，独立计时复跑。用后端已消除或从未执行的候选验证降级排序。拒配保留真实诊断，不能以其他配置代测 | AC-03 |

## 7. 验收标准

- **AC-01 · work** 所有冻结样本逐例对账，真实执行与排除数相加等于分母。采信行的输入、配置、可执行件、进程归属 100% 可追溯，语义差异 0，V-01 与 V-02 分清两条入口。
- **AC-02 · work** 四类均有结论。每个入围点至少一条真实负载的动态证据和一个邻近拒绝样本，主张精确计数者须通过 V-03 的已知次数校验。未归因部分明列。
- **AC-03 · work** V-04 完成后按[门槛 M](../design/strategy/v06-ace-performance-roadmap.md#gates)估算上限，交 0 或 1 条规则。报告原配置和 speed 的收益余量与误差，禁止把上界报成实测收益。
- **AC-04 · review** 独立核对 V-01～04、完整分母、热点归因与舍弃条件，重算排名并重放首选或否决样本。计时污染、错件与无证据推断均不通过。
- **AC-05 · merge** 冻结提交复核受影响组并集、结论、归档和清理。1490 为十的倍数，按实际交付及最近 `covered_commit` 单独核 `cargo t all` 批量回归责任。

### T-01 · 采样前登记

专树 92c13c0069、auto-down ec81459e1b。以真实 43（81−38）直接 Gen1 编译中的文本长度查询 `mn_coll_str_len` → `ac_rt_text_scalars` 为待证热点，核 PID、调用点、受检 MIR，主指标为 gen1-observe 的 stages_ns.compile，不含 AV、Worker 及制备。目标为估算可省上限，零命中则否决。每臂至少 10 次，无探针交错 AB/BA，同源 A/A。门槛 M 为中位降 ≥10% 且超同指标噪声下限（两组相对差绝对值、各自相对 MAD 取最大），整链同后端改善超噪声，制备与峰值中位增幅各 ≤5%。五例、准确拒绝及八项事件各权重一，Worker 已含编译不再相加。时间与实际分配字节单列排名。优先同块、可证、真命中，按去重后可消除动态成本占实际总量估上限并扣分析重验。证据不明列缺口，零命中和已消除降级，F14、微例只作辅助。perf_event_paranoid=4，优先隔离观测自有子进程。

### T-01～02 · 同源观察与模板对照

T-01 · 专树 d5588b8dd5。指南 §2、§8，jobs=12、栈 32 MiB。runtime-dev 2.59 s、dev 工具 52.64 s、去调试 Worker/Bridge 0.08/0.24 s、release 制备器和三个 1481 例程 69.91 s、release mir-hotspots 1.08 s。17:29:38 全机空闲。perf stat -e task-clock -- true 首拒 255 / 0.04 s，未改机器。PID、ELF、祖先缺失与重复采样反控首轮 0.14 s、补重复 0.06 s。执行 `target/release/examples/mir-hotspots --root "$P" --phase prepare` 23.41 s，强冷 21.722 s，内核和树 1,616,200 KiB。66 → 94 模块，指纹 591db9e8338c、装配 ebc518d3ce1b，none/backtracking 非 PIC 2,373 单元，ELF 663498ee489e，13,369,064 B。

`--phase verify` 显式诊断 34.72 s，14/257/43/17/42/missing_name 逐对 3.728/3.591/3.677/3.689/3.715/3.331 s，五例 ABC 280/140/210/280/210 B，AV 与原生值一致，错误 bind.unresolved 0 23..35 且无 ABC 和 Bridge。既有事件批 12.602 s，八例 0.943～1.739 s，值 49/49/50/51/49/冲突−10 无产物/49/[(7,7),(12,5)]。20 次 Gen1 的 PID、启动 tick、祖先与 ELF 已核，排除零。43 直接 .728 s，Worker 准入/编译/桥/链接/产物 1.404/.756/.030/.059/.005 s，带观测。P/hotspots 的 manifest.json、rows.jsonl SHA256 前缀 18a7833be438、81e20a8a8bf2。错 PID 及替换 Worker 摘要拒绝。T-04 另验实际 A/B ELF 对调。

T-02 · 8fb260e668，17:35:24 核空闲。release 入口 0.15 s，`--root "$P" --campaign f14 --phase prepare` 19.43 s，随后 `--phase f14` 6.06 s、`--phase no-template` 1.75 s。四文件 app、typed、instances 与原预算 536870912，报告与 worksheet 逐字一致（SHA256 前缀 f0f1bac04024/e455b8884db1），TYPE Box_bool/Box_i32、wrap_i32、CALL 131..138。单元 1092，object 0ca07eca68a1，0x7a8748 起 3916 B。F14 普通 PID 18628、GDB 子 19090、Worker 19095，各 2.090/2.169/1.378 s。无模板 19263/19282 各 .614/.714 s。直接在 ELF 函数入口及七处 LDR+BLR 计数，use_matches_suffix 17 次，七点分别 17/17/17/17/17/9/9，共 103，空白对照全零。Worker 仍拒 gen1.scope.project。P/f14 的 manifest.json 与 rows.jsonl SHA256 前缀 421c7a6efbb2/f2ac654db981。末尾空行待 T-03 修正。

### T-03 · 四类机会及限制

7a0281b75f，增加现有 ace-lowering 的 dev 依赖，锁文件一行改变使源指纹变成 54e641734bee，装配和 ELF 摘要不变。按新身份复建并重放。release mir-hotspots 14.14 s，初验 --micro 0.67 s。运行 `target/release/examples/mir-hotspots --root "$P" --campaign t03 --phase <阶段>`，依次 prepare 35.52 s（工具 11.565、强冷 23.617）、micro-build 1.85、micro 1.08、witness 2.21、sample 3.54、mir 3.76、f14 6.80、no-template 1.98、verify 36.33 s（六对 3.807/4.297/4.692/3.751/3.554/3.214，事件批 12.542），均 rc=0。V-01 20 次及 V-02 的 17/103 对全零复现。17:42:44～17:43:05 另见 auto-video 在构建，1490 先前占用视图受沙箱限制，不能保证全机独占。本轮仅诊断，正式可比时间归 T-04。P/t03 的 manifest.json、rows.jsonl、micro.json SHA256 前缀 e358e0594abc、92e8c36e682c、038e1a054896。复核 rustfmt、diff --check，已去掉 T-02 末尾空行。

- **长度与重复检查。** 43 的首个长度见证为 pf_env_get_opt 块 0 的 View 20 → StrLen 21 → BorrowEnd 20。F14 的 use_matches_suffix 块 2 两次借用根槽 0，视图 16 和 21 分别结束。九个受检单元未见相邻同视图重复。七例 V-03 均执行两次 ac_rt_text_scalars，空串、ASCII、你好、非 BMP 的相邻机会各 1，20×标量数+字节数分别 0、63、46、24。借用结束、写入、集合投影为 0，结果 22/21/22。投影两次实际移出、借用、求长、结束、放回。保留 UTF-8、错误及可见 TEXT-SCALARS。
- **所有权。** d_main 首次 share、env_get 首次 move、pf_env_get_opt 块 6 首次 clone，沿 clone_value → clone_shallow → ac_rt_own_clone 复制 13 B。其后 encode_into 使用原 key，不能改成最后使用的移动。
- **分配与复制。** 字面量和首个深复制各写 13 B。集合两轮分配与释放各 40,634/40,628，文本各 33,180/33,174，live 和 invalid 均归零，峰值 6,701,870 B 和 114,497 B。九单元 358 槽含 291 临时。累计分配字节与可省字节未测全，不能据此声称收益。
- **标量替换、逃逸与内联。** PID 54064 见证，54305 的 787 栈样本中 Auto 自身 22、运行及支持 765、未知 0，均与无探针报告及 ABC 相符。最近 Auto 帧 hex_val 121（自身 0，机器码 1,260 B，23 槽含 19 临时），paged_get 110（自身 1，916 B），decode_utf8 52、hex_to_bytes_parts 40、rule_name_len 29。hex_to_bytes_parts 有两处调用 hex_val，前者含子调用 161。含下级的 frame_open 332、frame_leave 116、memcpy 293 有交叠。24 帧上限、暂停与调度会造成偏差。长度函数栈样本为零，另有动态见证。不能把栈占比换算成节省或跳过帧、别名、列表、清理和预算检查。

暂不选变换。T-04 在原树同步 1483 后按 V-04 双配置、独占时窗复核，并补真实 ELF 换件、缺符号和异结果反控、完整分母及未归因上限，固定组待跑。

## 8. 执行步骤

确认后从 Spark `master` 建 `~/autostack/.wt/lang-1490/auto-lang`，分支 `plan-1490-dev`。遵守[专树及证据规则](../design/strategy/v06-ace-performance-roadmap.md#workflow)，主检出仅记计划进度。

- [✅] T-01 work，依赖 1481。核基面与样本，先冻结主指标、排序及上限，新增 §5 调查入口及身份反控，执行 V-01，闭合 AC-01 的来源核对。
- [✅] T-02 work，依赖 T-01。通过独立 Gen1 探针重放 F14 与 Worker 拒绝，追踪 `use_matches_suffix`，执行 V-02，闭合 AC-01。
- [✅] T-03 work，依赖 T-02。对照 `hir_adapter.rs`、对象及运行库路径，分四类归因，执行 V-03，闭合 AC-02。
- [ ] T-04 work，依赖 T-03、1483。按 V-04 和 §6 固定组复核，记录可复建参数、排名与反例，闭合 AC-03。
- [ ] T-05 review，依赖 T-04。独立复审冻结提交、V-01～04、规范影响和未验项，记录 AC-04 裁决。
- [ ] T-06 merge，依赖 T-05 通过。复核 AC-05，合回 master、更新路线和报告、归档，按守卫清理专树及材料，核批量回归。

## 9. 复审记录

`stage: new` · `PLAN-1490` · `plan_revision: 1` · `outcome: pass`（仅编制）· `next: work`（用户确认且 1481 交付后）。依据 `595d7013f1` 与 §4 所列设计。执行、实测和独立复审均未开始。

用户已确认批次 00e2119348 r1。2026-12-26 以已交付 1481 的 master@7f02da7324 为基面，专树 ~/autostack/.wt/lang-1490/auto-lang，分支 plan-1490-dev。材料归已登记 P。当前进入 T-01。1490 先取证，结论待 1483，计时窗口独占。

2026-12-28 · T-04 续行。1483 已交付，原树 92c13c0069..7a0281b75f 对 98a4bebf5a..5d0bfddb6b 三提交 range-diff 全等，同组补锁版 auto-parser@58dfaa8437。M8 已接 Worker project，V-02 保留 app 四文件、worksheet、原预算与无模板对照，另录 Worker 真实结果，禁止沿用旧拒绝。生成前端样本和锁按现版核验。P/renew/m7-c1 从空根按 1525 独立制备，与本案计时隔离。T-01 主口径不变，先 A/A 再 AB/BA，固定每对 10 轮，每轮两臂交替先后，各 1 次直接 43，gen1-observe 无探针 stages_ns.compile，分母 40 次。六对与八事件按原权重诊断，另列 11 直接 AC 工程对照。只做筛查，不据配置差宣称变换收益。

## 10. 待澄清事项

采样能力与可用符号由 T-01 实测，无法定位时由 work 改用隔离的计数轮并复验灵敏度。仍不可归因则记录缺口。1491 只接受 T-04 已给出可证前提的唯一候选。
