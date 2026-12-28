---
plan_id: PLAN-1490
status: archived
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
current_step: 6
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

- 依据[路线与分工](../../design/strategy/v06-ace-performance-roadmap.md#order)、[中端专题 §1、3](../../design/strategy/ace-middle-end-optimization.md)、[Design 43 §3.1](../../design/43-ac-av-typed-mir-and-abc.md#ace-mir-clif)、[规范总览](../../specs/overview.md)、[实例化](../../specs/auto-ac/aac-instantiation-and-cte.md)及 [Gen1 服务边界](../../specs/auto-ac/aac-service-boundary.md)。1481 交付后可先并行只读分析，1483 提供配置证据后才定案。共享接口归 1481、1482。
- `595d7013f1` 上的 `tests/aac-syntax/src/native.rs::semantic_modules` 嵌入 `aac/semantics/instances/instances_types.at`。`use_matches_suffix` 由模板导入匹配等路径调用，含多处 `.len()`。`tests/aac-syntax/semantic_driver.at` 以模板存在或显式实例条件进入 `expand_instances`，普通算术样本不保证命中。历史 [1449](../../reports/plan-1449.md) 的批量时间不能给出此函数占比。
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

4. 按[统一量法](../../design/strategy/v06-ace-performance-roadmap.md#measure)预先冻结排序口径。在相同验证集上按可消除的实际工作占比估算节省上界，时间与分配分开排序，剔除重复归因，再扣分析与重验的预计成本。优先支持整轮改善、证据完整且风险低的同块机会。给出函数、输入、前提、拒绝条件、独立预期、反例、规则版本和回退动作。没有合法机会即可否决。缺失关键观测要记阻塞，不能当作零命中。
5. 合并时在[专题路线](../../design/strategy/v06-ace-performance-roadmap.md#order)更新结论和 1491 前提。1492 复用负载与淘汰原因。保持 M6 服务、M7 自举、M8 工程及 M8.5 分工不变。

### 规范增量

无。仅交付测量与筛选证据，公开模式、制备件、运行语义和缓存契约均保持原样。

## 6. 测试设计

以下为立项时的验证设计，实际结果见 §7。按[制备指南](../../guides/gen1-build-modes.md)和 1481 准备，显式构建 `--bin ace-aac-bridge`。T-01 拟提供 `cargo run --offline --locked --release -p ace-aac-gen1-conformance --example mir-hotspots -- --root "$P"`，`$P` 为本案登记目录，记录实际参数。work、review 选 `cargo t ace-aac-gen1`，若新增 native 观测补 `ace-native`。专项采样另列，不替代固定组。

| 验证 | 输入、入口及可区分结果 | 关联 |
|---|---|---|
| V-01 | 用 1481 的五例、`missing_name` 与真实消费者跑原始 Gen1。对照报告、ABC、AV、原生值和退出，拒绝例为 `bind.unresolved 0 23..35` 且无 ABC。调换两个配置的 ELF 或采样 PID 应被调查入口拒收 | AC-01 |
| V-02 | 以 `tests/aac-syntax/tests/semantic_conformance.rs` 的 `plan1252_t02a_f14_cross_module_same_short_name_and_body_import` 四模块为素材，按 `native.rs::run_instance_project` 的 app 包、清单与 worksheet 环境显式调用已准入 Gen1。核 `Box_bool`、`Box_i32` 与真实命中数，和无模板输入对照。原测试仅 Windows。Spark Worker 对合法 project 仍报 `gen1.scope.project`，多文件探针单列，不能代替 Worker | AC-01、AC-02 |
| V-03 | 固定次数的最小同块样本与跨写入、BorrowEnd、集合投影样本对照，核实际执行数与可复用数。空串、ASCII、“你好”标量 2 与字节 6、非 BMP 分列。丢失符号或追踪改变结果须标无效 | AC-02 |
| V-04 | 原配置与 1483 的 speed 逐点比对同 MIR 和发射对象，独立计时复跑。用后端已消除或从未执行的候选验证降级排序。拒配保留真实诊断，不能以其他配置代测 | AC-03 |

## 7. 验收标准

- **AC-01 · work** 所有冻结样本逐例对账，真实执行与排除数相加等于分母。采信行的输入、配置、可执行件、进程归属 100% 可追溯，语义差异 0，V-01 与 V-02 分清两条入口。
- **AC-02 · work** 四类均有结论。每个入围点至少一条真实负载的动态证据和一个邻近拒绝样本，主张精确计数者须通过 V-03 的已知次数校验。未归因部分明列。
- **AC-03 · work** V-04 完成后按[门槛 M](../../design/strategy/v06-ace-performance-roadmap.md#gates)估算上限，交 0 或 1 条规则。报告原配置和 speed 的收益余量与误差，禁止把上界报成实测收益。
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

### T-04 · 最终取证与量法

- 2026-12-28 Spark ARM64，批准快照 00e2119348 的 r1。原专树三补丁等值重放至含 1483 的 98a4bebf5a 后，50db9978de 接 M8 及全量读回，a8e05a1642 固定反例。除 Gen1 测试例、既有 lowering 的 dev 依赖与锁条目外不动生产者。P=~/autostack/plan-artifacts/plan-1490。T-01～03 仅作历史诊断，旧 Worker 边界和函数序号均已变化。
- 先设 TMPDIR=$P/tmp、AUTO_PLAN_ARTIFACTS=$P、RUSTC_WRAPPER 为空、CARGO_BUILD_JOBS=12、ulimit -s 32768。按[制备指南](../../guides/gen1-build-modes.md)在专树 target/aarch64-unknown-linux-gnu/runtime-dev 构建 collections、text、sched，设 M35_RUNTIME_DIR、ACE_AAC_COLLECTIONS_LIB、ACE_LINUX_TEXT_OBJECT 及 Rust 工具链 gcc-ld/ld.lld。离线锁版显式 dev 构建 ace-aac-bridge、gen1-worker、abc-av-run。专项另以 `cargo build --offline --locked --release -p ace-aac-gen1-conformance --bin prepare-gen1 --example gen1-cycle --example gen1-observe --example gen1-project-cycle --example mir-hotspots` 制备。只在专项显式运行，日常测试零新增、无隐式构建。
- `target/release/examples/mir-hotspots --root "$P" --campaign t04 --phase <阶段>`，每次新 campaign，从 prepare 起，A/B 分别 none、speed，均 backtracking、非 PIC、verifier 开、手写文件 0、generated-auto-av、规则关闭。两次强冷独立工具收据和 PIN，全序逐一绑定 ISA、对象与 ELF。先在 50db9978de 的 pre90 探路，全部 rc=0，A/A 噪声 4.5351%，A/B −4.2821%，不并样。锁定实际拒绝与计数后，在 a8e05a1642 的 t04 先计时后观测。14:32:46～14:36:56 +08，逐阶段先查占用，运行中每秒复核，全 11 段检测到的外部占用均 0。prepare/timing/micro-build/micro/witness/sample/mir/f14/no-template/verify/compare 分别 82.884/18.841/2.212/1.800/2.565/2.714/55.488/14.330/1.650/61.457/5.352 s，均 rc=0。长段是独立专项构建、全量降级或多样本批，非日常 case。A/B 的 census 分别 19.05/23.20 s，详细重降级 6.16/6.14 s，均未计入主指标。
- t04 的 manifest.json、origin.json、rows.jsonl、A/rows.jsonl、B/rows.jsonl、timing.json、comparison.json SHA256 前缀依次 b9972f06f30b70、5cccb6ba2313df、e1c1738c6ddd21、bd3993f64da1ea、3a7740dbf35b99、9fabe2e906fda2、bef8f50e5fd7e1。Gen1 ELF SHA256 前缀 5f357f593dea59、432dc8a84ff760。两臂重新降级的有序 MIR SHA256 均为 8480986377cb2011d381863d9228146a71a6c67375a4057c9a04fe8597f67bc6，3,828/3,828 项 MIR、符号、序号、估算字节与本臂制备追踪相符，逐对象摘要全变。每臂链接 3,825，三个 ctx_is_domain 定义因不可达未保留，无缺失当零。互换真实编译器副本双向均在准入时拒绝，副本正控先通过。错 PID、错 ELF、删观测符号表条目、异报告、异 ABC 均拒绝。

#### 对照及计时分母

1. V-01 每臂 6 次直接 + 6 次 Worker + 8 次事件 = 20/20 个 Gen1，零排除。核子进程 PID、启动 tick、祖先和 ELF，43 直接子 PID 2453019/2453873。五例值 14/257/43/17/42，ABC 280/140/210/280/210 B，报告、AV、原生、摘要全符。missing_name 首诊 bind.unresolved 0 23..35，无 ABC 或 Bridge。八事件 49/49/50/51/49/冲突 −10 无产物/49/[(7,7),(12,5)]。各权重一，带观测 Worker 五例 15.261/15.348 s，六例 18.121/18.224 s，另加事件 8.320/8.351 s，合计 26.442/26.575 s，不再累加直接编译。43 Worker 准入/编译/桥/链接/运行 A 2049/307/31/57/4 ms，B 2039/281/30/59/4 ms，不含其余父侧。每臂另跑 11/11 直接 AC 原生工程对照，1.037/1.097 s，body=43、signature=44、余项 42，不计入 Gen1。
2. V-02 每臂 2 输入 × 普通/计数 + 1 Worker = 5/5，排除零。F14 原 app 四文件、536870912、typed/instances、worksheet，核双 Box、wrap_i32 与 CALL 131..138，报告及 worksheet 等值。单元 2492，A/B 对象摘要前缀 0ca07eca68a1df/6c924bdc870612，机器码 3916/3692 B。LDR→B→BLR 相对偏移 A 416/504/640/720/864/1464/1544，B 412/492/616/696/844/1440/1520。入口均 17，七点 17/17/17/17/17/9/9 共 103，无模板全零。Worker 仍用原拼写，按当前 auto 包、Linux、MIR 无 worksheet 实际进入编译，定位 app.helper.wrap 的 ERROR source.module-missing 0 19..34，无 ABC、对象、ELF、Bridge、链接或执行，已固定此首诊，旧 scope.project 拒绝失效。
3. V-03 每臂独立重建 7 个直接 AC 标定件（相同标定链，非配置收益），每件原跑和 GDB 各一次，14/14，无排除。空、ASCII、你好、非 BMP 返回 0/63/46/24，标量与字节分列，各有 1 个结构候选。结束借用、写、集合投影返回 22/21/22，候选均 0。每件实际命中两次 scalars。主负载每臂另跑 witness 和 sample 各一正控、一观测，4/4，报告和 ABC 一致。
4. V-04 仅无探针 43 直接编译，33554432、8 s 原预算，40/40，零排除。各组 10，按 P50/P90/[min,max] ms 报告。A/A 为 303.402/304.942/[278.411,306.204] 与 280.740/305.644/[277.914,306.029]，相对 MAD 0.4581%/0.9299%，噪声下限 7.4692%。交错 AB/BA 为 304.152/305.702/[279.381,306.851] 与 303.271/305.701/[278.166,306.101]，相对 MAD 0.6984%/0.8672%。中位差 −0.881 ms（−0.2896%），配对差中位 −1.248 ms，P90 差 −0.001 ms，低于噪声。进程树峰值中位 104650/104294 KiB。强冷单次带观测制备 39.638/41.650 s，树峰值 2106072/3237696 KiB，内核高水位 2106072/2106408 KiB，启动 1 ms 后常规 10 ms 采样可能漏短进程或重复共享页。对象合计 23499968/23212792 B，ELF 15373024/15082304 B，去调试 13997240/13706520 B。强冷无命中，无函数或工程缓存，不重做 1483 编辑矩阵。单次制备与配置差均不能证明同后端变换收益。

#### 四类筛选与裁决

- 重复计算与检查。全体 181959 槽，临时 148651，206 个函数共 656 处 StrLen。按块、视图槽、定义和 BorrowEnd 分隔，甚至尚未扣除别名、调用、失败与事件风险时，两臂同视图重复和相邻重复已均为 0。use_matches_suffix 块 2 的视图 16、18、21 对应不同借用，不能跨越结束点复用。保留 UTF-8、错误和 TEXT-SCALARS。此规则在两臂可消除的动态操作、时间和分配上界均为 0，扣除分析和重验成本至多 0，低于 M 的 10% 与噪声门。
- 所有权。两臂实见 d_main 的 share、env_get 的 move、pf_env_get_opt 块 0 视图 20 求长，块 6 Clone 37 ← 0 后原 key 还须 encode_into，末次使用前提不成立。不能合并共享、转移和深复制。
- 分配与复制。首个成功 from_lit 和 own_clone 各 13 B，非累计。原生工程 ownership/error_cleanup/text_128 的分配和释放分别 2/2、12/12、129/129，峰值 814/2534/958 B，live/invalid 为 0。跨投影有两次移出和放回，未证明别名、释放和预算等价。除零命中规则外，可省分配字节未知，不拿峰值计价。
- 标量替换、逃逸与内联。43 栈 PID 2451349/2451370，A 的 165 样本中 Auto 自身 4、运行与支持 161。B 的 153 中 3、150。两臂未知 PC 及未见 Auto 帧均 0。memcpy 自身/含下级为 19/83、19/78，frame_open 为 1/49、0/52，frame_leave 为 8/18、6/17，后者口径重叠。最近 Auto 帧的 paged_get 单元 2730 为 6/4，规则查询单元 486 为 5/6，后者 47 槽含 46 临时，代码 5556/5492 B。含下级不是可消除时间，不能省略帧、可见分配或错误，也不能承受未界定的复制体积和失效范围。长度函数两臂均零栈样本却有真实入口见证，24 帧和暂停调度有偏，未解析的可消除比例仍未知。
- 时间与分配分别判定，零命中项降级，其余项缺合法性或无可计价的去重成本，均不入围。交 0 条规则，未运行改写或组合试验，不改变原 MIR、ABI、权限、检查、预算、公开模式和 M6～M8.5 认证。后续只向 1520 提供排除依据与负载，1491 仍须真实 AAC 与本案双重证据。

#### 制备、正确性与交接

- 1525 新入口在原专树执行 `AUTO_PARSER_DIR=$(realpath ../auto-parser) cargo run --offline --locked -p ace-aac-gen1-conformance --example prepare_m7_c1_three_gen -- --out "$P/renew/m7-c1"`，锁版 58dfaa8437，13:36:42～14:27:46，3064.321 s，rc=0。只并行编写独立调查例，生成及认证源码、依赖、配置未变，740 项清单全核。顶层 SHA256 bce9f3316237454b4a2b04c2ec2904b5b251cd0af15c51bfee1218350dd5cb5c。Gen2/3 编译器、Boot 与两类 ABC 全等。每代 821 行、752 required 全执行、零复用、646 PASS/4 FAIL/102 named_gap/69 no_paired_av_check，跨代差 0。1338 Spark 142 请求，8 拒绝、133 返回、1 溢出，含 1 个宽退出。正探针不代表真实语料获准。
- 双公开模式隔离验证首次漏设 ACE_PREPARE_GEN1_COMPILE_ONLY，prepare-gen1 在输出前 rc=1。依指南设为 1 后，显式 runtime-dev、dev Worker/Bridge 去调试和工具制备，`target/release/prepare-gen1 --mode <模式> --cold --cache-dir "$P/m8-final/cache" "$P/m8-final/<模式>"` 各 37.235/67.679 s。分模式设 ACE_GEN1_MODE、AAC1053_GEN1_DIR，`cargo test --offline --locked -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 --test spec_param_hir -- --test-threads=1` 各 5+4 通过，69.938/52.492 s。
- work：脚本 retry90.sh，P/work-check，显式 M7_C1_DIR 与 release 准入。固定 ace-native + ace-aac-gen1 联合 prepare-only --debug-tools 113.695 s 后 rc=2，scripts/test-governance/toolchains.json:128 仍取 Windows ace_trace_runtime.lib，Spark 有 libace_trace_runtime.a，未改条件或伪造库。此案加测试例读取已有 Native 观测，不改 Native 代码、协议或测试。直接职责组按 `python3 -B scripts/fixed-tests.py ace-aac-gen1 --prepare-only --debug-tools --out …/prepared-one` → `cargo t ace-aac-gen1 --run-prepared …/prepared-one/prepared.json --out …/validated` 单独复建，准备 1.335 s，运行 15.499 s，命令 15.914 s，78/78 全通过、13 原排除、未跑 0，子校验有效，三代 4 项 1.56/3.32/1.58/8.78 s。补 `cargo test --offline --locked -p ace-native --lib --test spark_async_port_1479 --test spark_elf_1391 --test spark_object_1390 --test spark_runtime_1404 -- --test-threads=1 --skip audit1027_utf_02` 77 通过、28 原忽略、10 过滤，另按原条件显式 spark_runtime_1404 三项和 runtime-release spark_1338 七项，1.984/0.637/16.334 s。Native 全组仍记制备受阻。无新增 warning，既有平台告警保留。固定组替换的 target/debug/abc-av-run 经原 dev 构建命令恢复，19 项 manifest 文件复核全符。
- 适用性：工作证据在 a8e05a1642e29d075750bd9e5de653fc0a4cc1d9，AC-01～03 完成，T-05 独立重算，T-06 冻结职责组及集成并集按同一范围重放。拟更新专题路线、两份专项进度及后续相对链接，公开契约无变化。

## 8. 执行步骤

确认后从 Spark `master` 建 `~/autostack/.wt/lang-1490/auto-lang`，分支 `plan-1490-dev`。遵守[专树及证据规则](../../design/strategy/v06-ace-performance-roadmap.md#workflow)，主检出仅记计划进度。

- [✅] T-01 work，依赖 1481。核基面与样本，先冻结主指标、排序及上限，新增 §5 调查入口及身份反控，执行 V-01，闭合 AC-01 的来源核对。
- [✅] T-02 work，依赖 T-01。通过独立 Gen1 探针重放 F14 与 Worker 拒绝，追踪 `use_matches_suffix`，执行 V-02，闭合 AC-01。
- [✅] T-03 work，依赖 T-02。对照 `hir_adapter.rs`、对象及运行库路径，分四类归因，执行 V-03，闭合 AC-02。
- [✅] T-04 work，依赖 T-03、1483。按 V-04 和 §6 固定组复核，记录可复建参数、排名与反例，闭合 AC-03。
- [✅] T-05 review，依赖 T-04。独立复审冻结提交、V-01～04、规范影响和未验项，记录 AC-04 裁决。
- [✅] T-06 merge，依赖 T-05 通过。复核 AC-05，合回 master、更新路线和报告、归档，按守卫清理专树及材料，核批量回归。

## 9. 复审记录

`stage: new` · `PLAN-1490` · `plan_revision: 1` · `outcome: pass`（仅编制）· `next: work`（用户确认且 1481 交付后）。依据 `595d7013f1` 与 §4 所列设计。执行、实测和独立复审均未开始。

用户已确认批次 00e2119348 r1。2026-12-26 以已交付 1481 的 master@7f02da7324 为基面，专树 ~/autostack/.wt/lang-1490/auto-lang，分支 plan-1490-dev。材料归已登记 P。当前进入 T-01。1490 先取证，结论待 1483，计时窗口独占。

2026-12-28 · T-04 续行。1483 已交付，原树 92c13c0069..7a0281b75f 对 98a4bebf5a..5d0bfddb6b 三提交 range-diff 全等，同组补锁版 auto-parser@58dfaa8437。M8 已接 Worker project，V-02 保留 app 四文件、worksheet、原预算与无模板对照，另录 Worker 真实结果，禁止沿用旧拒绝。生成前端样本和锁按现版核验。P/renew/m7-c1 从空根按 1525 独立制备，与本案计时隔离。T-01 主口径不变，先 A/A 再 AB/BA，固定每对 10 轮，每轮两臂交替先后，各 1 次直接 43，gen1-observe 无探针 stages_ns.compile，分母 40 次。六对与八事件按原权重诊断，另列 11 直接 AC 工程对照。只做筛查，不据配置差宣称变换收益。

2026-12-28 · T-04 计量完成，正式系列 t04 在 a8e05a1642 通过，双臂同视图重复均为 0。详见 §7。固定组与复审另记。

stage: work · execution_done · PLAN-1490 r1 · outcome: pass。2026-12-28，实施 a8e05a1642，已验 98a4bebf5a + 本案，主线 1be0d89fbe 只补簿记。证据、适用门与 Native 制备限制见 §7。next: final review。

2026-12-28 · stage: review · review_scope: final · verdict: pass · PLAN-1490 r1。独立审查 /root/review1490 仅提交 [复审记录](../../reviews/plan-1490.md) f53fa7577c，审定 a8e05a1642e29d075750bd9e5de653fc0a4cc1d9。AC-01～04 通过，未增债务或规范影响。核 70 行、106 步、238 次占用检查、40 个计时样本。重跑两臂微例、F14、无模板、witness 及身份反控，B 全量重降级 19.078 s 与 A/B 原件逐字节一致。强冷整行中的纯 prepare 37.682/39.764 s，计时记录观测器 PID 和准入 ELF，子 PID、启动 tick 与父链由诊断轮独立验证。栈触及 24 帧上限 63/61。AC-05 交 merge 执行。

2026-12-28 · stage: merge · PLAN-1490 r1 · AC-05。复审后在 1630b149f2 上重放 6 个提交，range-diff 六项全等，实施与复审逐文件一致，基面只改本案簿记。实施 eaa07b3bb3，复审与冻结 9ac32d0e9eb73ff52ac059425f81e2cf70c90b89，master 快进合入。无规范增量，更新[报告](../../reports/plan-1490.md)、专题路线、设计进度和 1491/1520 链接。交 0 条规则，1491 暂不实施。

冻结 9ac32d0e9e，按 §7 同命令复核。双模式集成各 5+4 通过，debug/release 命令 69.029/52.247 s。联合 ace-native、ace-aac-gen1 制备 44.877 s 后 rc=2，Spark 的 trace 静态库名称与固定工具清单的 Windows 名不符。直接职责组 ace-aac-gen1 独立准备 1.351 s，运行 15.671 s，整命令 16.084 s，78/78 通过、13 原排除、未跑 0，内部校验通过。三代四项 1.579/3.344/1.595/8.735 s。Native ARM64 主分项 77 通过、28 忽略、10 过滤，另显式 3+7 通过，整命令各 2.017/0.645/16.716 s，全组仍记制备受阻。三代清单 740 项及调查清单 19 项最终复核全符。

批量责任：PLAN-1490 为整十交付，按 c8dcf43a21 之后的提交窗口触发。主检出 crates/auto-host-runtime/src/host_runtime/time_shims.rs 有本案之外的未提交改动。auto-plan-regress 要求主检出除簿记外干净，cargo t all 在此时为 NOT_RUN，保留本地工作，未推进 covered_commit。

2026-12-28 · stage: merge · archived / cleaned。归档 6703b3b69e，清理前计划/复审/报告 SHA256 前缀 c4bae993f234、8cc215c3cf2f、99c8140a763d，26 个相对链接全核。核对 P 下原热点、F14、标定、t03、pre90、t04、工具、两次固定验证、篡改反例、公开双模式、三代、review、tmp 与专树 target，未发现外置输出。Spark find -P、lstat、属主、分支、进程与映射守卫通过。移除 ~/autostack/.wt/lang-1490/{auto-lang,auto-down,auto-parser}、空组、plan-1490-dev（67,292 文件、35,168,052,171 字节），删除 ~/autostack/plan-artifacts/plan-1490（2,640 文件、5,256,403,952 字节），刷新 policy.json，零持有。上次批次后新交 1517～1519、1523～1525、1483、1490，批量回归仍待干净主检出。

## 10. 待澄清事项

采样能力与可用符号由 T-01 实测，无法定位时由 work 改用隔离的计数轮并复验灵敏度。仍不可归因则记录缺口。1491 只接受 T-04 已给出可证前提的唯一候选。
