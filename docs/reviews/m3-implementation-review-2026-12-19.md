# v0.6 联合 M3 已交付计划独立复审

2026-12-19 · `stage: review` · `review_scope: internal` · `outcome: needs_fix` · 复审人 Codex，未参与所审实现。本文针对已归档交付开展横向复查，保留历史复审与归档状态。按[联合 M3 路线](../design/strategy/v06-m3-delivery-roadmap.md)核对，不纳入并行 M3.5、ROS2 专项、独立 AGE 阶段或另列的数组语法迁移。

**建议先修安装任务的恢复和过期检查、A2R 异步收尾与邮箱阻塞，再重建回归证据。** 本次提出 5 项高优先级问题、3 项中优先级问题。F1～F6 有定向重放，F7～F8 来自静态路径核查。已证实的历史交付仍可复用，M3 整体验收不宜据此直接签收。

## 1. 主线落点

审查过程中 1377 完成归档，计入 W5。按主检出的计划内容识别 34 份完成记录，其中 W1 有 6、W2 有 11、W3 有 8、W4 有 5、W5 有 4。路线共 50 项，这里没有把 34 份计划换算成产品完成百分比。

| 证据 | 核查结论 |
|---|---|
| 本地主分支 | 34 份均可找到对应实现、测试、规范或验收交付。所列 57 个代表提交均可从所属本地主分支到达。OS-088 同时核发行仓，OS-099 同时核 Man。只交核查结果的计划按其合同判断 |
| 计划内容 | 28 份在本地主线中已标 archived。另 6 份只有工作区终稿已归档，Git 中的文件虽已移入归档目录，文件头和复审记录仍旧。不得用目录位置自动认定完成 |
| GitHub | 27 份有已提交的 archived 状态。57 个代表提交中有 47 个在远端可达。另有上面 6 份，以及 Lang-1377 的归档未在远端。发行仓主线比远端多 17 笔，涉及 OS-088 的实际软件基线、Distro-002 更新和恢复记录。远端仍有 1377 的早期版本，缺本机 Phase B 最后修复及 r5 归档 |
| 不列为已完成 | UI-261 在本机计划为 executing 5/7，主线未发现该计划文件，专树仍在。Man-007 为 executing 0/9。其余未立项或未交付的路线项不作通过判定 |

**六份归档差异**　UI-250、251、252 分别在本地工作区为 7/7、8/8、7/7，提交内仍为 drafting 0 步。OS-099 与 Distro-002 为 8/8，提交内仍为 drafting 0 步。Man-006 为 9/9，提交内仍是 executing 2/9。应先核对本机终稿、复审依据与真实合入点，单独提交遗漏的记录。本次未替其他执行者提交工作区内容。

## 2. 需要处理的问题

<a id="install"></a>

### F1 · 高 · 安装任务中断后重复执行，Man-006 AC-04/05

[任务执行与恢复](../../../auto-man/crates/auto-man-install/src/service.rs#L584) 在运行前保存 Queued，`run_task` 内第 670、683、698 行只修改内存，直到返回后第 591 行才保存。`recover` 只处理 [is_in_flight](../../../auto-man/crates/auto-man-install/src/contract.rs#L124) 所列三态，不含 Queued。原 [V-05 测试](../../../auto-man/crates/auto-man-install/tests/core.rs#L435) 直接写入 Running 或 Reconciling，跳过了真实落盘路径。

**复现**　用原 `tests/core.rs` 的 FakeProvider 与持久化 InstallService。`submit(..., false)` 后驱动一次，提供方已更新假安装状态，在返回成功前释放假对象锁并触发可捕获中断。再从同一个存储驱动。正常组调用一次，中断组磁盘仍为 Queued，第二次驱动后调用累计两次，最终 Succeeded，`recovered=false`。这里只模拟中断边界，未杀真实系统进程或运行安装器。

**修复与复验**　执行外部写入前持久化可恢复的任务与变更前身份。读回提供方结果后再持久化终态。故障注入覆盖调用前、写入后至日志前、结果落盘失败。对安装、更新、卸载分别核外部调用次数和真实状态。另核 [NixProvider::desired_met](../../../auto-man/crates/auto-man-install/src/provider/nix.rs#L384)，更新只检查“仍已安装”不足以证明中断期间升级已经发生。不能确定时报告中断或待对账。

### F2 · 高 · 排队后目标易主仍会继续写入，Man-006 AC-03/04

[submit 第 507 行](../../../auto-man/crates/auto-man-install/src/service.rs#L507) 做过期判断，任务保存 state_token。第 671～685 行在真正执行前再次读状态，却只设置 before，未比较原令牌或重新核所有权。原测试覆盖预览到提交之间，遗漏提交入队到执行之间。

**复现**　假提供方中创建受管 helix 版本 1，提交卸载但不立即驱动。把同名对象换为版本 9、External，再驱动。对照组正常卸载。替换组仍调用一次 execute、返回 Succeeded，假外部对象已被移除。确认服务层没有拦截。真实 Nix 删除还取决于存储路径、元素和命令结果，本次未操作实际用户数据。

**修复与复验**　持锁后、外部动作前重验来源、scope、所有权、目标实例与计划时的状态。改用相同包名但版本或来源已变的输入必须拒绝并要求重规划，外部调用次数为零。恢复场景与 F1 一起测。

<a id="a2r"></a>

### F3 · 高 · 退出时可能先清空仍会被读取的捕获，Lang-1361 AC-02/04、1370 调度交接

[运行时第 757～782 行](../../crates/a2x-rust/src/sched_rt.txt#L757) 在等待已启动线程前对所有 lazy future 执行 `take(env)`，随后只等待第一次取出的线程列表。运行中的父任务仍可在第 646～681 行启动已登记的子 future。生成的[适配器](../../crates/a2x-rust/src/lower_coll.rs#L7239)直接按捕获下标取值。空环境会造成取值错误或越界。

**复现**　以 `a2x_sched_future_lazy` 创建捕获整数 42 的子任务，把句柄交给由 `a2x_sched_detach` 启动的父任务。主线程调用 `a2x_sched_drain`。父任务观察到 `draining` 后才调用 `a2x_sched_await_any` 等待子任务。子函数只记录收到的参数数目，不对空数组索引。对照为主线程在收尾前直接等待同样的子任务。

| 运行时 | 提前等待的参数数 / 剩余句柄 | 收尾中等待的参数数 / 剩余句柄 |
|---|---|---|
| 1361 前的调度器 `56af1427` | 1 / 0 | 1 / 1 |
| 当前 `e0b7ef36` | 1 / 0 | **0 / 1** |

换回旧调度器后捕获恢复，证明环境被提前取走是 1361 新增回归。未等待全部线程是既有缺陷。剩余句柄表示没有 join，不据此断言线程仍在执行。实测边界为生成运行时的函数调用，完整 Auto 源码到此并发路径仍需补验。

**修复与复验**　收尾时维护明确的任务所有权。已启动任务仍能引用的环境必须保留，等待新增任务也结束后再释放确定不会启动的捕获。用父子任务、未启动、正常、异常、取消及重复等待核最终值、读取先于释放、每个所有者只释放一次和剩余线程数为零。

### F4 · 高 · 有界邮箱满载时可能互相等待，Lang-1370 / 1361 邻接路径

[send 与 ask](../../crates/a2x-rust/src/sched_rt.txt#L466) 拿到全局 registry 锁后执行可能阻塞的同步通道写入。接收者在读取下一条消息前若先创建 future，也需要该锁。写入者等空位，接收者等锁。该路径早于 M3，不能归因于本轮实施模型。

**复现**　容量 1，先放入一条消息，再由第二个线程发送。让接收者在读消息前先创建一个惰性 future。探针通过锁状态控制先后次序。容量 2 的相同业务顺利收发两条，容量 1 时双方均到达等待位置，2 秒截止仍未退出。实跑 send，ask 同结构静态复核。

**修复与复验**　在锁内取得所需的发送端和端口，阻塞发送移到锁外，校验关闭与发送失败后的端口清理。容量 1/2 分别测 send、ask、关闭、取消和重试，不以增大容量消除反例。

<a id="ledger"></a>

### F5 · 高 · 现有固定组确有红项，Lang-1368、1369、1372 与 1370 批量交接

[台账校验器](../../crates/auto-test-cases/src/obligation_ledger.rs#L253) 遇到首个不匹配就返回。历史 D-BATCH-03-S07-STDLIB-PIN 指向 S-07，当前首先报 L-04。独立扫描 [162 行台账](../../crates/auto-lang/test/cases/ace-m2/m2-cert-985/ab-obligations.tsv) 中 159 条带摘要引用，发现以下 **18 条失配**，复跑原 `p985_*` 八个测试为 **3 通过、5 失败**。五个红项有共同前置故障。

| 文件及最近相关提交 | 涉及记录 | 期望 → 实际 SHA-256 前 16 位 |
|---|---|---|
| m2-denominator.md · `336454a` | L-04、L-46、A-12 | `74e924166831684f` → `ad5fb744cb670a13` |
| m2-stdlib-data.md · `caf76f3` | S-07、S-17、S-18 | `9c71d3d15809c996` → `c909a8acb8f5c922` |
| m2-stdlib-io.md · `8cb71d1` | S-08～S-15、LIB-M2-05、LIB-M2-07、B-02 | `87caeba4bb5a53f1` → `0bdca48cb49320e3` |
| m2-stdlib-network.md · `8cb71d1` | S-16 | `2bb9b1975b369ec0` → `613524de208110c3` |

先由规范责任人逐条确认新文本仍覆盖原义务，再一次性修正受影响的引用。核原始矩阵、缺行、重复行、待定行带收据和范围变异均命中预期分支，随后完整重跑 `cargo t auto-test-cases`。1370 已如实记录批次失败。

**既有校验弱点**　[第 277 行](../../crates/auto-test-cases/src/obligation_ledger.rs#L277) 用 `actual.starts_with(pinned)`，未限制摘要恰为 16 位。空串或匹配的短前缀也满足条件。当前台账的失配与此不同。建议补空串、截短、非十六进制和错误全长摘要的负控，依据 `path:sha16` 合同，先要求恰好 16 个十六进制字符，再与实际摘要的前 16 位做完整比对。

### F6 · 中 · 链接错误归类过宽，Lang-1375 AC-03

[unlinkable_float_runtime_gap](../../crates/auto-test-cases/src/ac_gen1.rs#L703) 以子串包含 `undefined symbol: fmod` 判定已知缺口，`fmodf` 检查也被前一条件覆盖。抽取生产函数和真实 GapNote 定义运行。`fmod`、`fmodf` 正确命中，`printf` 正确不命中，但 `fmod_extra` 以及 `fmod` 与另一未定义符号并存时也被归到同一缺口。结果仍未通过，风险在于新的故障会被已有责任记录掩盖。

按链接器消息逐个提取完整符号，仅在所有待归类原因均满足已知集合时归入该缺口。补单独未知、相近名、混合错误、多条已知名，以及不相干诊断中的引用。保留独立的 D-1375-02 链接支持工作。

### F7 · 中 · 生产者与安装方对同一份清单判定不同，UI-251 AC-03、OS-099 AC-01/03

静态对照发现两处可区分输入。[生产者](../../../auto-ui/crates/auto-ui-tools/src/a2r_linux_pkg.rs#L640) 写入 `X-AutoOS-Engine=a2r`，但第 352～376 行只检查 AppId 与 Exec。[安装方](../../../auto-os/host/desktop/src/linux_pkg.rs#L443) 还要求引擎字段。仅漏该字段时两侧结论不同。反向对照中生产者第 530～536 行核发布记录的 `signature_status`，安装方解析了该字段，在第 631～798 行的逐项比对中未核它。这里只涉及已声明的来源状态一致性，M3 此包仍按摘要验收。

建议共用同一套正常件与逐字段变异件，区分包内桌面入口和安装器生成的启动菜单。两边核实际入口、引擎、发布状态和错误阶段。保留 ARM64 开发包与 Aunix 发行包的独立目标约束。未在 Aunix 实机重放。

### F8 · 中 · 异步 FFI 提交异常分支缺少端口回收，Lang-1374 AC-01/02

静态路径见 [foreign_exec.rs 第 3524～3548 行](../../crates/av-core/src/foreign_exec.rs#L3524)。非零提交结果调用 cancel 后还会 retire，但 invoke 返回错误或导出 panic 标志时只调用 `cancel_async_wait`。该函数移除回调登记并取消端口，普通端口建于 4546、4699～4711 行，`event=false`。第 4390～4414 行只对事件端口调用有上限的 settle，普通端口的 released 项仍在 open 中。登记已被移除，后续回调在 4583 行就返回，无法走 4599 行的回收。此分支早于 M3，1374 的新测试覆盖非零提交与迟到完成，尚未覆盖这两个异常出口。

先确认异常路径是否已把所有权移交给外部。确定未移交时统一清理登记和端口，已移交时须等最后访问结束。用受控提供方分别触发拒绝、导出 panic、正常完成、迟到完成，循环核槽数、端口数和旧回调隔离。不得因等待结束就提前释放外部仍会访问的缓冲。

### 观察边界与已有债务

- **跨线程余额只能按实际所有权解释。** 同一 8 字节字符串在同线程分配和释放后为 0，跨线程后分配线程读到 +8、释放线程读到 −8，读取长度均为 8。见 [coll.rs](../../crates/a2x-rust/src/coll.rs#L1821) 与 [1361 V-05](../../crates/a2x-worker/tests/cases/plan1361_owned_async_capture.rs#L516)。原计划明确使用跨线程事件核对，单线程数字不能证实泄漏。后续需同时核所有权转移和最终进程级余额。
- **回归与认证仍有明确缺口。** 1375 留存 Gen1 单代 553 PASS、50 FAIL、149 named_gap、69 排除，合计 821。D-1375-01 的旧映射、D-1375-02 的链接和 D-1361-01 的 931 金样漂移须分别处理。931 的 5/5 首败为历史证据，本次未重跑，不能同 F5 的五个失败合并计数。见[现有债务](../plans/KNOWN-DEBT-AND-RISKS.md)。
- **平台结论。** 1377 的 r5 最终记录为 Aunix 2,174 键中 2,059 通过、115 跳过、0 失败，原 67 个失败键均已重验通过。T-07 第二轮记录中标准库 17/17 通过。保留 §9 的责任确认及 1378 增量回签豁免。1378 只验证 x86-64 控制台并定位桌面首阻断，未运行 GUI，ARM64 成本交 S3e。不能将这两案外推为完整桌面、所有后端或 AAC 认证。
- **1377 已披露的标签差异仍存在。** [原生代码](../../crates/native/src/typed_entry.rs#L73) 生成 `mn.trap.div-zero`，而 [Linux 验证器](../../scripts/ace_linux_suite.py#L372) 列的是 `mn.trap.div-by-zero`。当前分母未要求该标量标签。扩展除零用例前要补两种来源的正反控，不重复计作本轮新缺陷。另见 1377 §9 的 N1。§10 沿用的回签待办与 §9 最终裁定不同，接手时以 [最终复审](plan-1377-final.md) 为准。

## 3. 逐案验收与源码核查

按各案 §7 扫描 205 个计划内 AC 编号。下表记录每案复查重点、代表性实现或证据提交，逐项区分代码、测试与调查任务。AC 栏是原合同范围，未为 205 项逐一重新签发通过。未列新缺陷的项目仅表示本轮未取得相反证据。原验收命令、实测和规范沉淀见计划 §5～9，六份未提交终稿见 §1。

**公共语料交叉核对**　在冻结树读取 `crates/auto-lang/test/cases/language.suite.ad`，按文件、Case ID、Probe 和 VM 标题重算。47 份作者文件均在清单内，821 个不同 Case ID，2,875 个 Probe 加 229 个 VM 共 3,104 项。含 AV 753、ac-direct 751、ac-native 3、A2R 670、A2PY 670、Gen1 28。仅核来源和数量，不把声明、跳过或工具准备算成实跑。

下表的 † 标出只有工作区完成归档的计划，‡ 标出未进入所核远端的提交。提交按交付内容选取，包含测试、规范和调查结果。跨仓判断按对应仓库的分支核对。

### Wave 1

| 路线 | 计划与修订 | AC 数 | 代表提交 | 核查依据与发现 |
|---|---|---:|---|---|
| A01 | [Lang-1352](../plans/archive/1352-m3-language-feature-matrix.md) r1 | 5 | `3bf500cf35` `a62a17dc0f` | 核 `language-feature-matrix.md` 的 16 个领域、作者文件与目标检查。W1 的 737 例、2,784 项检查是历史分母，后续按 1375 对账。 |
| A02 | [Lang-1353](../plans/archive/1353-m3-aac-corpus-reconciliation.md) r1 | 5 | `62070b7b76` | 复算 AAC 单代的 510 通过、18 失败、120 个具名缺口、89 排除，共 737。交付物为语料取证，未承诺 Gen1 全绿。 |
| A03 | [Lang-1338](../plans/archive/1338-ace-memory-safety-acceptance.md) r1 | 10 | `dc33d2b51b` | 核 `plan1338_memory_safety` 的移动后读取、重新初始化和失败出口。P0/P1 证据限定于 Windows x64，异步捕获另见 F3。 |
| B01 | [UI-249](../../../auto-ui/docs/plans/archive/249-m3-linux-entry-and-app-packaging-decision.md) r1 | 5 | `7d5b541dc1` | 核 `linux-entry-and-packaging-decision.md` 的 AV、A2R 与直接 AC 分工。对照 B02、B03 和 B10 的实际入口。 |
| C01 | [OS-098](../../../auto-os/docs/plans/archive/098-m3-release-scope-freeze.md) r1 | 5 | `79af4bc869` | 核 `m3-release-app-scope.md` 首发 Notes、Explorer、AutoTerm、Launcher、Settings 五项。Counter 为独立验收样例。 |
| D01 | [OS-088](../../../auto-os/docs/plans/archive/088-autonix-software-baseline.md) r3 | 10 | `15bec308d6`<br>发行仓 `75a1b6e487`‡ `a7eb914bf9`‡ `0c16bb5eae`‡ `20de5c479c`‡ | 跨仓查 `software/catalog.nix`、`modules/software-baseline.nix` 和 `test-software-catalog.py`，对照 GStreamer、Fcitx5 与 ISO 记录。发行端提交仍在本地。 |

### Wave 2

| 路线 | 计划与修订 | AC 数 | 代表提交 | 核查依据与发现 |
|---|---|---:|---|---|
| A04a | [Lang-1354](../plans/archive/1354-m3-public-case-and-array-oracles.md) r1 | 5 | `503ece8859` | 核 23 个已有 Case 的 43 个目标缺口与定长数组正反例。区分新增目标检查与新增语料。 |
| A04b | [Lang-1358](../plans/archive/1358-m3-scalar-expression-and-text-boundaries.md) r1 | 6 | `a46611a9b2` | 核 `guarded_fdemote` 和 `float-boundaries.case.ad`，对照原生标量、集合及闭包路径的有限值溢出与 NaN。 |
| A04c | [Lang-1359](../plans/archive/1359-m3-array-slice-and-store-parity.md) r1 | 6 | `93a04c7f51` `91909b8f06` | 核定长行、只读切片、跨程序状态恢复、AGE 字段拒绝与 A2C 拒绝。检查旧测试对归档材料路径的依赖。 |
| A05a | [Lang-1360](../plans/archive/1360-m3-a2r-borrows-and-moves.md) r1 | 6 | `96a87a0788` | 核 `lower_coll.rs` 的嵌套行借用及 `plan1346_dynamic_array_a2r.rs` 的移动后使用反例。与 1363 的赋值求值顺序一起检查。 |
| A05b | [Lang-1361](../plans/archive/1361-m3-a2r-owned-async-captures.md) r1 | 7 | `fa0d92328b` | 核 `sched_rt.txt`、捕获适配器和 `plan1361_owned_async_capture.rs`。退出时子任务读到空环境，见 F3。另有 F4 和跨线程计数边界。 |
| B02 | [UI-250](../../../auto-ui/docs/plans/archive/250-m3-linux-av-window.md) r1† | 6 | `a45a10c121` | 核 `ace_node_desktop.rs` 与 `plan250_linux_av_window.rs`，检查运行前提供方准入、独立窗口与 RQ 入口分流。 |
| B03 | [UI-251](../../../auto-ui/docs/plans/archive/251-m3-a2r-linux-app-package.md) r1† | 7 | `905f03325b` | 核 `a2r_linux_pkg.rs` 的整包生成、校验和启动身份。与 B05 对同一异常件的结论有差异，见 F7。 |
| B04 | [UI-252](../../../auto-ui/docs/plans/archive/252-m3-unix-rqhost.md) r1† | 6 | `9b963ba563` | 核 `desktop_protocol/linux_ipc.rs` 与 `linux_rq_clients.rs` 的用户目录、属主、旧 PID 和实例隔离。图形输入与呈现沿用历史证据。 |
| B05 | [OS-099](../../../auto-os/docs/plans/archive/099-m3-linux-launch-and-package-consumption.md) r1† | 6 | `c8e355e2ab` `2c69958a02`<br>Man `5f039ec70f` `9dfb24a18a` | 跨仓核 `linux_pkg.rs`、`ace_host.rs` 和 `cmd_run.rs` 的清单与 `--av-window`，见 F7。B07 的公开入口联调仍需单独验。 |
| D02 | [Distro-002](file:///E:/AutoOS/src/auto-os-distro/docs/plans/archive/002-m3-system-update-and-recovery.md) r1† | 6 | `cd9762909e`‡ `9e56e04685`‡ `afe986fd0b`‡ | 核 `docs/verification/M1-CHECKLIST.md` 中 G0/G1 运行与默认代的区别、双回退和 F01/F02。未重做虚拟机快照、升级或回退。 |
| D03 | [Man-006](../../../auto-man/docs/plans/archived/006-install-cli-and-nix-provider.md) r7† | 10 | `b6af5f932a` `41ada00ebf` `2aba94e241` | 核 `service.rs`、`provider/nix.rs` 和 `tests/core.rs`。补测真实排队、存盘和恢复顺序，见 F1、F2。 |

### Wave 3

| 路线 | 计划与修订 | AC 数 | 代表提交 | 核查依据与发现 |
|---|---|---:|---|---|
| A06a | [Lang-1362](../plans/archive/1362-m3-scope-return-and-recursion.md) r1 | 5 | `8dba699e55` | 核作用域、递归入口及返回推导，对照 `native/src/driver.rs` 中 `effective_language_entry`、语义视图选择和具名闭包。 |
| A06b | [Lang-1363](../plans/archive/1363-m3-call-defaults-and-closures.md) r1 | 5 | `25050d0440` `c3dffdbd20` | 核 `default_args_963`、`lower_coll.rs` 的默认参数和高阶调用。交叉检查共享右值求值与可变借用先后次序。 |
| A06c | [Lang-1364](../plans/archive/1364-m3-generic-constraint-composition.md) r1 | 5 | `56f8c85fb0` | 核 `cst/project.rs` 的继承成员查找、独立约束组合与分派。保留既有语法边界。 |
| A06d | [Lang-1365](../plans/archive/1365-m3-comptime-diagnostics-and-budgets.md) r2 | 5 | `2b7e5b26ef` | 核 `source-cte/tests/plan1365_ct_recovery.rs` 的求值预算、依赖和失败后恢复，区分编译期诊断与 AV 后续输出。 |
| A07a | [Lang-1366](../plans/archive/1366-m3-package-identity-and-visibility.md) r1 | 5 | `52bf4d40bf` | 核包绑定及重导出中的私有可见性、名称身份，追到类型检查中 `[]byte` 的字面量上下文。 |
| A07b | [Lang-1367](../plans/archive/1367-m3-global-initialization-and-ownership.md) r2 | 5 | `f05fa9a461` | 核 `module_packages_960.rs` 中的菱形依赖、一次初始化及 A/B/C 代际隔离。23 个工程需分端核算跳过、未声明和启用项。 |
| A07c | [Lang-1368](../plans/archive/1368-m3-stdlib-surface-and-json-csv.md) r2 | 5 | `082fa55315` | 核 `plan1124_json_csv.rs` 的重复键、CRLF、UTF-8 和资源边界。数据规范更新后有 3 条摘要失配，见 F5。 |
| A07d | [Lang-1369](../plans/archive/1369-m3-stdlib-file-and-network-parity.md) r2 | 5 | `786ef47c8a` | 核 `httpclient_1184.rs` 的拒绝后命中计数及 `sys_d01_d06_1064` 的文件替换与恢复。I/O 与网络规范共 12 条失配，见 F5。 |

### Wave 4

| 路线 | 计划与修订 | AC 数 | 代表提交 | 核查依据与发现 |
|---|---|---:|---|---|
| A08a | [Lang-1370](../plans/archive/1370-m3-async-task-cancellation.md) r1 | 5 | `c044a71b42` `4eca3e966e` | 核 `plan1090_tasks_actors` 的取消与恢复。满邮箱及退出次序缺少覆盖，见 F3、F4。历史批次失败复核见 F5。 |
| A08b | [Lang-1371](../plans/archive/1371-m3-generator-ownership-and-close.md) r1 | 5 | `3eb377c6e2` | 核 `aggregates_m2_965` 的生成器交错、移交和关闭，保留 `1089.close-finally-once` 的直接 AC 跳过。 |
| A08c | [Lang-1372](../plans/archive/1372-m3-error-unwind-and-writeback.md) r1 | 5 | `e371b18a74` `fbbb2f4c84` `6d29c3cca4` | 核 `av.rs` 的先写回后释放及 `plan1087_errors.rs` 的故障注入。分母文档更新影响 3 条记录，见 F5。 |
| A08d | [Lang-1373](../plans/archive/1373-m3-ffi-callbacks-and-clock.md) r1 | 5 | `2eb7fa1642` `caa80a819a` | 核 `callback_bridge.rs` 的代际租约、同步回调池、userdata 令牌，以及有符号时钟的边界输入。 |
| A08e | [Lang-1374](../plans/archive/1374-m3-async-ffi-terminal-states.md) r2 | 6 | `7d327a737a` | 核 `foreign_exec.rs` 的等待、取消、重复与迟到回调。非零提交结果和两条异常路径的清理不同，见 F8。 |

### Wave 5

| 路线 | 计划与修订 | AC 数 | 代表提交 | 核查依据与发现 |
|---|---|---:|---|---|
| A09a | [Lang-1375](../plans/archive/1375-m3-corpus-and-gen1-reconciliation.md) r2 | 6 | `c5bb2531d1` `5ff593cb11` | 复算同源集合，核 `ac_gen1.rs` 中缺口归类。相似符号与混合链接错误可误归类，见 F6。 |
| A09b | [Lang-1376](../plans/archive/1376-m3-windows-three-backend-acceptance.md) r2 | 6 | `5d064ea189` | 核 Windows 选中与实际报告。AV 753 项中 752 通过、1 项墙钟错误后隔离通过。直接 AC 636、A2R 670 当次通过。保留标准库首次缺 DLL 记录。 |
| A09c | [Lang-1377](../plans/archive/1377-m3-aunix-language-and-stdlib.md) r5 | 10 | `56ed86765a` `0681bbaa21`‡ `e0b7ef36d1`‡ `755a61529d`‡ | 核 r5 Phase B 代码与 T-15 同版 12 批历史记录、原 67 个键、标准库和豁免边界。远端仍是 r2 草案，不能用远端复现本地终稿。 |
| B10 | [Lang-1378](../plans/archive/1378-m3-native-comparison-and-counter.md) r2 | 6 | `ebff2e8022` `511b13d613` | 核直接 AC 同源控制台对照及 Counter 入口调查。现有材料只能支持桌面首阻断定位，GUI 与 ARM64 实跑另验。 |

## 4. 版本与复验方法

### 核对依据

按 v0.6 联合 M3 路线、各计划获批修订、对应模块现行规范和原有验收预期核对。合入以主线上的交付内容为准。归档终稿与提交正文比较时统一换行，1354、1358、1359 的混合换行未计入内容差异。对照 `git show <提交>:<计划路径>` 与工作区文件头，查找移入归档目录但内容未更新的情况。用 `git ls-remote` 核主分支指针，再以 `git merge-base --is-ancestor` 检查 §3 所列 57 个代表提交。不能凭同名分支、提交标题或旧的跟踪指针判断已推送。

| 仓库 | 分支 | 本地 reviewed_commit | 远端取样 |
|---|---|---|---|
| auto-lang | master | `755a61529da7ebe7c41d2ee22e372d5b4108da61` | `e2a94093d648a4ba789a845863709030c283c296` |
| auto-ui | master | `39ac8828792c95cba509bf0dcd0ef999f15298c7` | `bfb9209d2b8a912e5aa865d5550be3bfd944508b` |
| auto-os | main | `0d30af3bbcd8a3ac718106f919935a143f9c2728` | `0d30af3bbcd8a3ac718106f919935a143f9c2728` |
| auto-man | master | `d3fd848132d6eda64c876f781da8ef3ea6ead73c` | `80527ac43d8e6c0eb3b99cf9860edc4cb01862f2` |
| auto-os-distro | main | `afe986fd0bc6579008ec5c5ca52eea217cdcde9c` | `48e7b770be6cee72f0edf39f4ac5ca466c34720f` |

- 代码复验用 `D:/autostack/.wt/review-m3-e0b7/` 下两个 detached 工作树。auto-lang 基线 `e0b7ef36d16c37a279e078a092a4ac8bb04a3c63` 到上表采用点仅改文档。稍后主线 `c5b6db1ed4` 补 1377 清理回执，核至 `e1c64876b4` 仍无新增代码差异。auto-man 取上表提交。A2R 对照仅将 `sched_rt.txt` 换为 1361 前一版 `56af142719d24ce2bad1df10c6cdeca435635f9e`。
- 表中 † 六份计划以工作区文件为完成声明。取样 SHA-256 前 16 位为 UI-250 `207a438f47ee137b`、UI-251 `d69cfe0ebb0b66e3`、UI-252 `80661fbb4bfb825e`、OS-099 `eda03b425bcd19b6`、Distro-002 `9d7e7a05c1cd2c0f`、Man-006 `a29fed021a3bc873`。它们不能代替已提交的归档记录。
- 复审没有重跑全量固定组、完整前后端链路、Aunix 图形与装机、Spark ARM64 或真实 Nix 写入。未逐条重新执行所有归档 AC、测试变体与 SD 的发布步骤。历史记录、静态追踪和本次重放分别注明。审查结论针对已列版本，不从模型名称推断实现质量。
- 本次只增加这份内部复审报告。无规范增量、无设计和路线变动，不改归档文件、原 §9、活动计划、债务状态或生产代码。以上 F1～F8 是新增复核意见，不改写原复审结论。

### 定向重放记录

1. **Man-006**　隔离清单复用 `auto-man-install` 包、锁文件、原 `src/lib.rs` 和 `tests/core.rs` 假提供方，单独添加 §2 的两组输入。用 `cargo test --offline --manifest-path <scope>/Cargo.toml -j 2 --test history audit_ -- --nocapture --test-threads=1`，临时目录和构建输出均指向独立材料目录。首次单项冷建约 12.55 秒。补齐两组后退出 0，整命令 1.736 秒，其中构建约 1.54 秒。中断对照和注入分别为 16.394、15.412 毫秒，换主对照和注入为 12.275、14.790 毫秒。探针捕获模拟中断并记录外部调用次数，退出 0 表示取得反例，不表示满足合同。
2. **A2R**　从 `coll.rs` 取 `COLL_TRAP_HEAD/MID/TAIL`、`COLL_REST` 开头至 `a2x_str_len` 之前及原 `a2x_str_to_owned`，拼接完整调度器和驱动。初版探针漏引最后一项导致编译失败，补上原函数后 `rustc --edition=2021 -C debuginfo=0 runtime.rs` 成功，耗时 0.449 秒。逐场景启动独立进程。同线程和跨线程为 0.157、0.008 秒。提前等待与收尾等待为 0.008、0.009 秒。邮箱有余量为 0.008 秒，满载 2.014 秒到期。对照版编译 0.515 秒，提前和收尾两组为 0.085、0.009 秒。
3. **台账和 Gen1**　通过 `#[path]` 引原 `sha256.rs`、`obligation_ledger.rs` 并取 `ac_gen1.rs` 原 `GapNote` 和分类函数。`CARGO_MANIFEST_DIR` 指向隔离树 `crates/auto-test-cases`。`rustc --edition=2021 --test receipts.rs` 用时 0.429 秒，独立编译上下文有 `LEDGER_SCHEMA` 未使用告警。`receipts.exe p985_ --test-threads=1 --nocapture` 退出 101，0.058 秒。失败的原用例为 `p985_real_matrix_validates`、`p985_missing_row_is_red`、`p985_duplicate_row_is_red`、`p985_pending_row_with_receipt_is_red`、`p985_target_scope_deferred_rows_are_red`。`m3_gap_probe` 的五种输入记录耗时 0.069 秒。
4. **材料**　`probe.rs`、`runtime.rs`、`baseline.rs` 和 `receipts.rs` 的 SHA-256 前 16 位依次为 `9eae420f32a40855`、`eca9ef8ad1c6ffb6`、`35e27864e6a9da5f`、`519b799eb453aab5`。已核两树无改动和忽略残留，`wt-guard.ps1` 检查两树及材料路径均为 clean。两树已移除，清理 `D:/autostack/plan-artifacts/review-m3-e0b7/` 共 359 个文件、170,249,488 字节，仅注销本轮登记。

## 5. 建议处理顺序

| 顺序与责任 | 可并行的工作 | 复验出口 |
|---|---|---|
| 优先 · Man 安装服务 | F1、F2 共用任务状态与锁边界，由同一人处理。先于 D05 消费 | 中断重开不重复写，过期目标不写，真实普通用户 profile 复验有前后身份和命令计数 |
| 优先 · A2R 运行时 | F3、F4 共用调度器，先明确收尾语义，再处理阻塞发送。和 Man 并行 | 从合法 Auto 输入复现或证明入口不可达，补收尾、容量和关闭控制，核 `cargo t ace-a2x` 及受影响消费者。独立保留 931 旧债 |
| 优先 · 规范与测试 | F5 可独立推进。规范修改和摘要验收一并提交 | 159 条引用逐条可核，八个原测试命中各自预期，再核整个 `auto-test-cases` 组 |
| 随后 · 三条独立复验 | Gen1 归类 F6、UI/OS 包身份 F7、AV FFI 生命周期 F8 | 分别交混合错误分类、双端同件同判、失败循环与迟到完成的资源计数 |
| 联合签收前 | 补查六份终稿，核发行仓和 1377 推送范围，复核版本差集 | 由责任方核实候选、旧债和分仓门禁，再按 J01～J03 复验。保留 UI-261 和 Man-007 的在途状态 |
