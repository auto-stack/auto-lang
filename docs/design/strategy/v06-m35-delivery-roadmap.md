# v0.6 M3.5 · Spark 与 ARM64 联合交付路线

2026-12-24 · r28 · [联合签收与交接](v06-m3-m35-execution.md) · [本地 Linux 两案](#local-linux) · [交付总览](#dispatch) · [Windows 与 Aunix x64 集中验收](#w-route) · [Spark 交接模板](../../guides/m35-spark-execution.md#w-handoff) · [Windows 队列](#windows) · [Spark 队列](#spark) · [交接与并行](#parallel) · [S4d 双端交接](#s4d) · [本批四案](#batch3) · [计划索引](#plans) · [首发应用与容量评估](#later) · [版本路线](../../roadmap-v0.6.md#v06-m35) · [Design 83](../83-spark-native-linux-and-arm64.md) · [执行指南](../../guides/m35-spark-execution.md) · [M3 联合排期](v06-m3-wave45.md)

**目标**　按 [Spark First](../83-spark-native-linux-and-arm64.md#spark-first) 组织开发。S 线 25、[X 线](#cross) 5、[D 线](#d-route) 8、[W 线](#w-route) 5、[L 线](#local-linux) 2。共 **45 个交付单元，全部闭项**。[S5b](#s5b) 沿用 OS-105 原始台账，首发五款补验，非首发 89 行按用户裁定移交 M8 完成后。

<a id="dispatch"></a>

## 0. 交付总览与两端签收记录

**45/45 个单元全部归档/闭项（M3.5 S5d 有条件联合签收完成）。** 57 份主线跟踪文件中 57 份已归档：[1445](../../plans/archive/1445-m35-spark-explorer-aac-term-repairs.md)、[OS-112](../../../../auto-os/docs/plans/archive/112-m35-spark-arm64-joint-revalidation.md) 与 [1420](../../plans/archive/1420-m35-joint-milestone-signoff.md)（[联合报告](../../reports/plan-1420.md)）均已完成复审与归档。签收后 OS-113 已关闭 Spark 两项应用债务并补齐来宾交互。Windows 已核对采用版本，Web 断言已复验关闭。M3 和 M3.5 共用 [`v0.6-M3.5` 阶段标签](v06-m3-m35-execution.md#joint-tag)。详见[遗留债务与后续复验](v06-m3-m35-execution.md#sequence)。

**采用版本**　区分原实测、变基后主线和实际装载版本。保留原始首次失败，首发 9 行、AutoTerm 包差额、S5b-K 业务子项各自核对。[Win 交接](v06-m3-m35-execution.md#win-start)列出候选、冻结制品与恢复来源。

**分派边界**　Spark 负责 Linux/ARM64 和 KVM/QEMU Aunix/ARM64，按[交接模板](../../guides/m35-spark-execution.md#w-handoff)交版本、来源、失配拒绝和恢复证据。Win 核 Windows/x86-64 与 Aunix/x86-64。两份 Spark 计划均已独立归档，1420 已接收四环境证据。

**查阅说明**　下表保留各案原分工、依赖与交付条件。核对原始结果时以各案第 8、9 节为准。后续版本沿用证据前先核对输入、锁文件与实际装载件，仅复验受影响的范围。

<a id="windows"></a>

### Windows · 本机实施与集中验收

W1、W2、W3a、W3b 和 W4 均已归档。下表保留各线交付时的范围，当前 Windows 与 Aunix x64 结论以 W4 终账为准。

| 分工与顺序 | 计划 | 交付范围 | 验收记录与原交接条件 |
|---|---|---|---|
| Win-A 已交接 | [1385 · S3a](#s3a) 已归档 7/7 | `81f8488cfb` 的目标定义、测试及缓存边界已交 Spark，1390、1398 已采用 | W2 核 Win64 回归，D-1385-01 由 [1417](../../plans/archive/1417-win64-coff-uninitialized-section-restore.md) 修复并复验 |
| Win-B 已归档 | [1389 · X0](#x0) 已归档 8/8 | 2026-12-19 工具、46 项专测及真实 B/A/C、坏副本与 v2 恢复、显式换路和回收验收完成；独立复审 pass。临时 B 只读授权已撤，SDK 直送仍待写权限 | 下游 X1～X4 按归档 §9 与指南复用；SDK 反向只签显式 relay 有界；真实传输级断线未注入 |
| 已释放 | [1396 · D6](#d6) 已归档 7/7 | 两端已复核 `ace-syntax` 180/180，清理完成。结果已交 W4 | 仅复用身份相符的结果，仍须核 1394-r02 及 1395 的其余范围 |
| 原 1377 Agent | [1397 · S4d](#s4d) 已归档 | W 负责的 H1、同版制备及 H4 复核均已完成 | 同代 Windows 回退命令保留 |
| Windows 发行仓 | [OS-100 · S4e](#s4e) 已归档 10/10 | 发行候选 `6151fbd` 经 W/V 制备、S/V 复核。两代 Nix 输出、闭包和恢复证据已交 H3 | 发行仓主线由 Windows 维护，真实菜单及业务恢复归 OS-102 |
| W1 | [1399](../../plans/archive/1399-m35-windows-language-aac-acceptance.md) 已归档 | 47 通过，含 1413-W | 交 1401 核采用版本 |
| W2 | [1400](../../plans/archive/1400-m35-windows-native-abi-acceptance.md) 已归档 | 47 通过、1 已批准不适用 | 交 1401 核 ABI 与回退 |
| W3a | [UI-278](#w3a) 已归档 | 42 通过、2 已批准不适用、原 15 待验已在 W4 闭项 | 保留 T-08 豁免和 DEBT-024/025。见 1401 终账 |
| W3b | [OS-102](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md) 已归档 | r14 共 70 通过、50 已批准不适用，已交 H4 | 核 V-09、现场与恢复证据 |
| W4 | [1401](../../plans/archive/1401-m35-windows-milestone-signoff.md) 已归档 8/8 | 274 键全部闭项，221 通过、53 已批准不适用、0 失败、0 待验、0 受阻；剩余项为债务 D-1401-01～04 | 已由 [1420](../../plans/archive/1420-m35-joint-milestone-signoff.md)（[报告](../../reports/plan-1420.md)）完成复核并归档 |

**Win 顺序（已完成）**　[1420](../../plans/archive/1420-m35-joint-milestone-signoff.md) r4 已完成 **M3.5 S5d 有条件联合签收**并归档（`T-07` `cargo t all` 34/35 PASS / 1 FAIL，`D-BATCH-1419-AAC-ROADMAP-PIN` 已闭环，当轮 `D-BATCH-1420-WEB-SUBSTR-TEST` 于后续批次关闭），保留 1419 历史结论。

<a id="spark"></a>

### Spark · 三项修复合一，两种 ARM64 环境集中复验

1. [1445](../../plans/archive/1445-m35-spark-explorer-aac-term-repairs.md)（✅ 已归档 8/8，`pass` 0/8，[报告](../../reports/plan-1445.md)）由 auto-lang 牵头，闭环 Explorer AV/RQ 受限打开、AAC 1044 `AD89A6904D953C7A`（关闭 `D-BATCH-1419-AAC-ROADMAP-PIN`）与 AutoTerm 目录/侧车绑定。
2. [OS-112](../../../../auto-os/docs/plans/archive/112-m35-spark-arm64-joint-revalidation.md)（✅ 已归档，`pass` 0/5，[报告](../../../../auto-os/docs/reports/plan-112.md)）由 auto-os 牵头，交付 Linux/ARM64 20/20 窗口矩阵与 S5b-K Aunix/ARM64 20 格（10 A2R pass / 10 AV excluded），两项跨仓回归已交 [1420](../../plans/archive/1420-m35-joint-milestone-signoff.md) 登记为开放债务。

3. **签收后复验**　[OS-113](../../../../auto-os/docs/plans/archive/113-m35-spark-final-repairs-and-revalidation.md)（✅ 已归档 8/8，`final pass`，[报告](../../../../auto-os/docs/reports/plan-113.md)、[终审](../../../../auto-os/docs/reviews/plan-113-review.md)）已交付 Spark 端 Launcher AV（`auto-launcher@49a4b79d`）、Config A2R 侧车密封（实测 `30ca3d95`，变基交付 `0b9445f5`）与来宾 Notes/冻结 Explorer（`73807229`）四窗真实交互补验（Linux `win-20` 20/20，ARM64 `s5bk` `10 pass + 10 excluded`）。已交 `1420 T-04`，按[执行表](v06-m3-m35-execution.md#spark)和[Explorer 冻结版](v06-m3-m35-execution.md#explorer-freeze)追溯，保留 1420 有条件签收及原统计口径。

以下保留已有来源及其交接范围。
| 分工与顺序 | 计划 | 交付范围 | 验收记录与原交接条件 |
|---|---|---|---|
| Spark-A 已交付 | [1390 · S3b](#s3b) 已归档 | ARM64 受检对象、符号、重定位及 A09E 双目标恢复已核 | 1391 已复建。W2 核 Win64，OS-102 核 x86 ELF 执行 |
| Spark-A 已交付 | [1391 · S3c](#s3c) 已归档 7/7 | Spark 最小控制台与标量出口实跑，见[报告](../../reports/plan-1391.md) | 1404 已接运行库。Win64 交 W2，旧 Linux 交 OS-102 |
| Spark-A 已交付 | [1404 · S3d](#s3d) 已归档 | [ARM64 直接 AC 运行库](../../reports/plan-1404.md) 已验 Text、集合、调度与系统包 | [S3e](#s3e) 已扩语料，D4 已接原生入口，W2 和 OS-102 分别验 Win64 和 x64 Linux |
| Spark-C 已交付 | [UI-275 · D5](#d5) 已归档 | 保留 Spark 八条序列、Windows 15 窗、Aunix 6 窗的实际范围。收尾记录另核 | W3a 补原生 100%，W3b 核真实指针输入及采用版本差额。UI-277 已独立验收 X11 |
| Spark-B 已交付 | [1397 · S4d](#s4d) 12/12 | 双端逐键核对通过，离线工具已补强 | Aunix 验收结果交 OS-102 复用 |
| Spark-C 已交付 | [UI-277 · S2d](#s2d) 已归档 9/9 | Spark X11 同源 AV、A2R 双模式三轮 12/12，双开 4/4，宿主失联重开 2/2 | S2e、OS-101 复用[核验方法](../../../../auto-ui/docs/guides/spark-counter-matrix.md)，W3a/b 按采用版本复验 |
| Spark-D 已交付 | [1398 · S4a](#s4a) 已归档 | [Spark AAPCS64 标量与双向调用](../../reports/plan-1398.md) 已验，GNU x64 已制备 | OS-102 V-09 验 SysV，W2 验 Win64，S4c 已验回调 |
| Spark-D 已交付 | [1403 · S4b](#s4b) 已归档 | [Spark 结构体按值互调](../../reports/plan-1403.md) 已验，GNU x64 已制备 | OS-102 V-09 验 SysV，W2 验 Win64 |
| Spark-D 已交付 | [1405 · S4c](#s4c) 已归档 | [Spark 回调和 POSIX 端口](../../reports/plan-1405.md) 已验，GNU x64 已制备 | OS-102 V-09 验 SysV，W2 验 Win64，直接 AC 另验 |
| Spark · 原生编译器 | [1406 · D4](#d4) 已归档 | [原生 Host、Bridge、CT 与 Gen1 标量](../../reports/plan-1406.md) 已实跑 | W1/W2 和 OS-102 集中验收，M7 接完整自举 |
| Spark · 应用 | [Notes-009 · S2e](#s2e) 已归档 7/7 | [真实 Notes 四格](../../../../auto-notes/docs/reports/plan-009.md)已验中文编辑、拒写保旧保稿、重试和重开 | S5b、W3a/b 按采用版本复验，OS pin 尚未采用侧栏修复 |
| Spark · 桌面交付 | [OS-100 · S4e](#s4e) 已归档 10/10 | H1～H3、安装预检和非图形恢复通过 | OS-102 已交 H4，1401 已核原版，1420 已核换版差额 |
| Spark · 应用盘点 | [OS-101 · S5a](#s5a) 已归档 9/9 | 29 入口、28 产品、5 款首发。原盘点的检出状态按版本重核 | [S5b 产品计划](#s5b)逐个验业务，S5c 复核实际工作量 |
| Spark · 应用验证 | [S5b](#s5b) 原案已归档 6/6 | [OS-105 · S5b](../../../../auto-os/docs/plans/archive/105-m35-spark-apps-acceptance.md) 收编五款首发并完成 21 个已检出后续入口 `ace_acceptance.py` 实跑（已验 48 / 失败 6 / 阻塞 1 / 未验 91） | Notes-009 为 S2e 来源，仍核产品版本差额。非首发 89 行保留到 M8 完成后 |
| Spark · 计量与决策 | [1408 · S5c](#s5c) 已归档 8/8、[1409 · D7](#d7) 已归档 7/7 | 1408 核 174 组和独占计量，1409 五类场景均保留原入口 | 缺同版对端权重，未发布总体迁移比例。交 S5d 核对 |
| Spark · 本地窗口 | [UI-279 · L1](#l1) 已归档 | Spark 已验证 AV 独立窗与 RQHost，确认错连被拒且原 X11 可恢复 | 按 [操作指南](../../../../auto-ui/docs/guides/spark-weston.md)复建环境。仅覆盖本机软件渲染，UI-277 已单验 X11，OS-102 另交 Aunix x64 证据 |
| Spark · 来宾可行性 | [OS-103 · L2](#l2) 已归档 | ARM64 KVM 两次新写层均进入 COSMIC，Counter 进程补库后三次交互通过 | L2 仅作基准。OS-111 已完成五款目标包实跑，OS-112 已补验采用版 |

**接收规则**　原工具、产品、包或图形会话发生变化时先作差额复核。首轮交付按 [S5b](#s5b) 追溯，采纳新版本须核受影响场景。

<a id="parallel"></a>

### 两端交接与并行边界

[分平台交接表](v06-m3-m35-execution.md#handoff)以实际运行系统和架构分行。Spark 负责 Linux/ARM64 与 KVM/QEMU 来宾 Aunix/ARM64。Win 负责 Windows/x86-64 与 Aunix/x86-64。来源计划提交本机结果和复现输入后独立复审归档。W4 汇总 x86-64，S5d 再核两端。

| 可以并行 | 需要排队或复核的部分 |
|---|---|
| 1391 已交启动与 ELF，1398 已交付 | 目标、发射及 Cargo 注册按 **1385 → 1390 → 1391** 交接。以 [1390 报告](../../reports/plan-1390.md) 和[文件分工](#writers)核采用提交 |
| 1397 与 D6 的交接 | [D0 人工回签](../../guides/m35-spark-execution.md#d-work)仍可用。1397 与 Native 线协调 Cargo 特性，固定组配置和脚本按 [D 线顺序](#d-route)合入。X1 公共接口变更需核原 UI 消费者 |
| UI-277 已交 W3a/b | 取 UI-275 的同源候选与 UI-277 的双开、断连判据。跨案复用先核版本、输入与目标，真窗预约错峰 |
| OS-100 与 OS-101 可并行 | OS-100 主写安装态检查，OS-101 只读组合、维护清单工具。OS-101 不改 gitlink 或发行配置。D04 与 OS-100 同改发行属性时先交采用版本 |
| 1398 已核 1385 的目标定义 | 1398 主写 AV 调用和 provider 加载。1390、1397 已交付。修改共享目标注册或静态准入时核实际版本并复验消费者 |
| Spark X11 与 Windows 主办的桌面验收可分机并行 | Windows 原生与 VMware 内 Aunix Wayland 预约独立操作时段。普通案不连来宾。Aunix 收件恢复、目标验收、重启和大批测试错峰 |
| [C 开发通道](../../guides/m35-spark-execution.md#dev-tunnel)支持 Spark 自主联调 | C 的成功记录单列。正式交付优先 B、备用 A。按[分段采用](#handoff)区分传输、产品实跑和发行切换 |

交接时给出计划号、仓库、冻结提交、输入摘要、主机与目标、实际用例和结果、未验项及下一位负责人。接收方复核身份，输入变化时重验受影响部分。Windows 不跑 Linux/WSL 用例。

<a id="first"></a>

## 1. 首批分发与交接

本节保留各案的交付依据。领取新任务先看[当前分派](#dispatch)。

| 代号与正式计划 | 开始条件 | 阶段产物和实际验收 |
|---|---|---|
| <a id="s0a"></a>S0a · [1379 Spark 机器、工具链与构建准入](../../plans/archive/1379-m35-spark-host-baseline.md) | ✅ 已归档（2026-12-18，基面 `9823e5c20`） | 交主机与源身份、原生工具及干净树冒烟（`ace-syntax-runtime`、`ace-av-core` `cargo check` 通过）；报告 [plan-1379](../../reports/plan-1379.md) |
| <a id="s0b"></a>S0b · [1380 原生编译、测试成本与并发容量](../../plans/archive/1380-m35-spark-build-and-test-cost.md) | ✅ 已归档（2026-12-18，基面 `e71e4827f`） | 独占计量：冷 `1.76s`/复建 `0.11s`/单点增量 `0.28s`、`ace-syntax` 准备 `30.164s`/热测 `2.207s`/`2.202s`（175/175）、Spark 四组 `91.865s`（48/48）、建议维持 `build.jobs=12`；报告 [plan-1380](../../reports/plan-1380.md) |
| <a id="s1a"></a>S1a · [1381 Linux 原生工作区与测试工具](../../plans/archive/1381-m35-arm64-linux-host-tools.md) | ✅ 已归档（2026-12-18，合入 `22fa63717`） | `ace-syntax` 原生闭环（`175/175 PASS`）、宿主/ELF 架构门禁、`infra-fixed` `132/132 PASS` 与后续显式组接入规则；报告 [plan-1381](../../reports/plan-1381.md) |
| <a id="s1b"></a>S1b · [1382 AV 的 AArch64 系统调用与平台 I/O](../../plans/archive/1382-m35-arm64-av-platform-io.md) | ✅ 已归档（2026-12-18，合入 `419e35588`） | `ace-spark-platform-io`（12/12）闭环：AArch64 C UAPI 全表校对、6B 文件/页边界/子进程超时/回环、`mn-linux-av-runner` 实跑及 x86 AC 常量隔离交 1385；报告 [plan-1382](../../reports/plan-1382.md) |
| <a id="s1c"></a>S1c · [1383 AV 与 A2R 原生同源执行](../../plans/archive/1383-m35-arm64-av-a2r-parity.md) | ✅ 已归档（2026-12-18，合入 `76526aa08`） | `ace-spark-av`（4/4）与 `ace-spark-a2r`（19/19）原生闭环，ELF64 `AArch64`、1078/1085/1365/1090/1370/1115 与错件拒绝全验；报告 [plan-1383](../../reports/plan-1383.md) |
| <a id="s1d"></a>S1d · [1384 原生标准库、文件与回环服务](../../plans/archive/1384-m35-arm64-stdlib-baseline.md) | ✅ 已归档（2026-12-18，合入 `98ce0f066`） | `ace-spark-stdlib`（13/13）与 `infra-fixed`（132/132）闭环：ELF64 `AArch64` `.so` + 架构门禁、JSON/CSV 1368、文件/原子替换与 9 场景 HTTP 回环恢复；报告 [plan-1384](../../reports/plan-1384.md) |
| <a id="s2a"></a>S2a · [UI-263 Spark X11 与 Aunix Wayland 构建配置](../../../../auto-ui/docs/plans/archive/263-m35-spark-x11-and-wayland-profiles.md) | ✅ 已归档（2026-12-19，合入 `auto-ui` `b9f8c730`） | 显式 `linux-x11` 开发特性与纯 Wayland 发行配置隔离（4 张发行树 0 X11）；Spark X11 点击/双实例/无显示恢复与 Aunix Wayland `chart-widgets` 20/20、独立 `ui_counter`、错架构静态拒收均通过（`examples/file-dialog` 正交 `UI-261` 路由债已单列） |
| <a id="s3a"></a>S3a · [1385 AC Native 目标、ABI 与缓存隔离](../../plans/archive/1385-m35-ac-native-target-identity.md) | ✅ 已归档（2026-12-19，合入 `81f8488cfb`） | `TargetDesc` 三目标身份与分级守卫，未实现的 ARM64 发射具名拒绝，A09E 按目标轴准入；Windows `ace-native` 556/556、`case-ac-language-parity` 636 PASS；报告 [plan-1385](../../reports/plan-1385.md) |

**原生线三个开发位的建议顺序（历史）**　第一轮由一位负责 1379 并转 1380，一位负责 1382，一位负责 1381。独立 UI 位可同时核 UI-263。若共用三位，1379 交机器身份后先排 UI-263 的构建，计量另占低负载时段。1385 可以先做读查，待空位接入。第二轮先交 1383 样本和 1384 平台模块，再扩 A2R 实包与受检窗口。冻结的性能计量与大编译、模型负载和图形性能测量错开，互不改动会话和系统状态。

<a id="cross"></a>

## 1.1 X0～X4 · 三机部署与应用交叉构建

[Design 83 §5.1](../83-spark-native-linux-and-arm64.md#cross) · [Design 83 §5.2](../83-spark-native-linux-and-arm64.md#transfer) · [三机部署指南](../../guides/m35-spark-execution.md#transfer) · [UI 配置与发布](../../../../auto-ui/docs/design/autoui/m3-linux-runtime-and-delivery.md#m35-cross)

| 代号 | 正式计划 | 立即可做与后续输入 | 交付 |
|---|---|---|---|
| <a id="x0"></a>X0 | [Lang-1389 三机部署通道与结果回收](../../plans/archive/1389-m35-spark-aunix-transfer.md) | ✅ 已归档 8/8（2026-12-19，合入 `a8a55c813d`；独立复审 pass） | `scripts/aunix_transfer.py`、fixture 与 46 项专测；真实 B/A（6 件逐项 SHA-256 相同）、[C 开发](../../guides/m35-spark-execution.md#dev-tunnel)、坏副本拒收、v1/v2 恢复、显式换路与 collect；SDK 反向仅显式 relay 有界，V-13/直接直送边界见归档 §9 |
| <a id="x1"></a>X1 | [Lang-1386 Spark 到 x86-64 的 Rust、C 和 C++ 工具链](../../plans/archive/1386-m35-spark-cross-toolchain.md) | ✅ 已归档（2026-12-19，合入 `a51d39bda`） | `scripts/aunix_cross.py` 交付（`test_aunix_cross.py` 14/14），语义指纹 `a605934d...`；Aunix 实跑 `v19` C/C++/Rust/混合（42）与 `v20` 混合（43）全绿，坏摘要执行前拒收 |
| <a id="x2"></a>X2 | [UI-264 Aunix SDK、目标库与 sysroot 版本化](../../../../auto-ui/docs/plans/archive/264-m35-aunix-sdk-sysroot.md) | ✅ 已归档（2026-12-19，合入 `auto-ui` `2e78d054`） | `scripts/aunix_sdk.py` 交付（`test_aunix_sdk.py` 14/14），Aunix OpenSSL 3.6.5 同 derivation 导入校验（`74e009a9...`，146 文件）、交叉链接与 `nix-ld` 装载（`compile_ver=runtime_ver=0x30600050`）全绿，冻结重放通过 |
| <a id="x3"></a>X3 | UI-265 · Spark 交叉构建 Counter 与 Aunix 实包验收 | 已归档，UI 仓归档提交 `aa7c08a3`，见[单包规范](../../../../auto-ui/docs/specs/runtime/linux-a2r-app-package.md) | X1 + X2 制备。Aunix Wayland 已验原件与变体、只读安装、独立窗、RQ 首帧与宿主失联。UI-275 可复用制备入口，本轮组件行为另验 |
| <a id="x4"></a>X4 | UI-266 批量制备 + UI-276 Notes 整包与 ui-desktop 补完 | 已归档。UI-266 合入 `796a434e`，Notes 当时受阻。Spark 的 UI-276 补完在当前历史合入 `dc165c73`，归档 `89b8491e` | 已验工具、批回滚、真实 `auto-os/apps/auto-notes`、ui-desktop、Aunix Wayland 双模式、坏件拒绝和失联。旧示例 `015-notes` 的代码生成问题单列，发行采用归 S4e |

**跨仓核对**　查 [UI 计划归档目录](../../../../auto-ui/docs/plans/archive/) 的 `265-m35-spark-counter-cross-package.md`、`266-m35-spark-batch-cross-delivery.md` 和 `276-m35-spark-notes-a2r-package-and-os-launch.md` §9。最后一份以 Spark 的 `89b8491e` 和上述完整文件名为准，同一历史另有同号 AGE 水面效果计划，不能互相覆盖或当成 X4 证据。Windows 同量成本和发行回退按实际记录另核。

**当前状态（2026-12-19）**　X0/1389 已归档：统一工具、正式 B/A 与同版对照、C 开发、坏副本拒收、v1/v2 恢复、显式换路和 collect 均已验。Aunix 仍以用户服务维持 C；Spark 上 `ssh aunix 'uname -m'` 实测为 `x86_64`。交付范围、原始摘要和限定（SDK 反向仅 relay、V-13 未新断线）见[归档 1389 §9](../../plans/archive/1389-m35-spark-aunix-transfer.md)。应用级产品验收仍归 X3/X4 等原责任案。

1. **Spark**　复用 X1 的交叉工具、X2 的 SDK 和 X3/X4 的包入口。按采用版本复核锁文件、工具、SDK 摘要和来宾代际，输入变化时在本案目录重建。受检发射器须能在 Spark 生成 Rust，若依赖失败按首错交对应的 1381、1382 或 1383 责任模块。
2. **Windows**　1389 已归档并交工具、B/A 同版对照与恢复收据，独立于 1377、1378。下游按各案复用；正式交付优先 B，改用 A 必须新起尝试并记录原因和收据。虚拟机完整重启后的自恢复仍留维护窗口。
3. **Aunix**　C 用于专项联调。正式候选先封包，窗口内用 B/A 收件再核非图形项。Windows 侧在 W 阶段通过 VMware 控制台操作 Aunix 的真实 Wayland 桌面，核 Counter、Notes、安装与恢复。Windows 原生与来宾结果分开记录。S4d、S4e 按各自验证结果独立切换，ISO 仍归发行仓。

<a id="plans"></a>

## 1.2 按主办机查找 45 个已闭项单元

[交付总览](#dispatch)沿用 45 个单元，Windows 主办 8 项、Spark 主办 36 项、语言仓牵头联签 1 项。原 50 份主线文件加首轮 5 份补案、本轮 2 份计划，共 **57 份文件**。语言仓 30、UI 仓 11、OS 仓 8、产品仓 8。跨仓支撑案另列，Notes-009 仅计 S2e。

**清点依据**　X4 的 2 份文件合计 1 个单元，S5b 的 12 份文件合计 1 个单元。57 份归档文件扣除重复的 1 份和 11 份，共 45 个单元。1445 的 AAC 修复在 S5d 批量回归中复验，不重复计数。1401 签收 W4，1420 联合签收 S5d。

| 主办机 | 路线 | 已归档，可按范围复用 | 联签记录 |
|---|---|---|---|
| Windows | S、X、D | [1385](#s3a)、[1389](#x0)、[1396](#d6) | — |
| Windows | [W 集中验收](#w-route) | [1399](#w1)、[1400](#w2)、[UI-278](#w3a)、[OS-102](#w3b)、[1401](#w4) | — |
| Spark | S0、S1 基础 | [1379](#s0a)、[1380](#s0b)、[1381](#s1a)、[1382](#s1b)、[1383](#s1c)、[1384](#s1d) | — |
| Spark | [S2、S3 原生开发](#batch2) | [UI-263](#s2a)、[UI-272](#s2b)、[UI-271](#s2c)、[1390](#s3b)、[1391](#s3c)、[UI-277](#s2d)、[1404](#s3d)、[Notes-009](#s2e)、[1407](#s3e) | — |
| Spark | [X 交叉制备](#cross) | [1386](#x1)、[UI-264](#x2)、[UI-265](#x3)、[UI-266 及 Notes 补充 UI-276](#x4) | — |
| Spark | [D 开发迁移](#d-route) | [1392](#d0)、[1393](#d1)、[1394](#d2)、[1395](#d3)、[1406](#d4)、[UI-275](#d5)、[1409](#d7) | — |
| Spark | S4 语言和桌面交付 | [1397](#s4d)、[1398](#s4a)、[1403](#s4b)、[1405](#s4c)、[OS-100](#s4e) | — |
| Spark | S5 应用覆盖与容量 | [OS-101](#s5a)、[1408](#s5c)、[OS-105 · S5b](../../../../auto-os/docs/plans/archive/105-m35-spark-apps-acceptance.md)、[首轮五案](#s5b)、[1445](../../plans/archive/1445-m35-spark-explorer-aac-term-repairs.md)、[OS-112](../../../../auto-os/docs/plans/archive/112-m35-spark-arm64-joint-revalidation.md) | [Spark 复验](#spark) |
| Spark | [L 本地 Linux](#local-linux) | [UI-279](#l1)、[OS-103](#l2) | — |
| 联合 | S5 里程碑签收 | [1420 · S5d](#s5d) 已归档 8/8 | [四环境有条件联合签收](../../reports/plan-1420.md) |

**首轮已有代码**　2026-12-18 同步时，auto-lang 的 `cc5db864c9` 已提供 AArch64 平台 I/O、`linux_platform_io_native.rs` 和进程内 F0 支持。auto-ui 的 `3c249287` 已给 Iced 和 tiny-skia 增加 X11，并接入进程内 ui980。此后 1382 已归档。UI-263 的开发特性隔离和 Aunix 发行配置验收已归档，UI-261 路由问题单列。UI-266 单独核预制 provider。

**首批资源安排（历史）**　若只有两个 Spark 实施位，先由一位做 1379 并转 1381，另一位核 UI-264 来源后优先做 1382。最小原生能力交付后并排推进 1383 和 X1，X1 有首个工具接口就回接 X2。UI-263 用单独图形窗口，可在任一实施位空闲时提前验证。1380 量测时暂停同机重载。Aunix 按 X0 小样本、X1/X2 探针、UI-263 发行配置、X3 单包、X4 整批预约窗口，1377、1378 可穿插错峰。

<a id="batch2"></a>

## 1.3 第二批 · 先接已有交付，再按两条路线并行

2026-12-18 · [工具和实测前置](../../guides/m35-spark-execution.md#batch2) · [AV 与 A2R](../83-spark-native-linux-and-arm64.md#ui-native) · [直接 AC](../83-spark-native-linux-and-arm64.md#ac-native)

**进度核对**　1379～1384、1386、UI-263、UI-264、UI-271 和 UI-272 已归档。第二批 S2b 由 UI-272 交付，UI-271 复用其独立 RQHost。S3b、S3c 保留 1385 的目标合同前置。四案均由 Spark 主办。

| 代号与正式计划 | 可立即开展的工作 | 实施前置、交付与下一项 |
|---|---|---|
| <a id="s2b"></a>S2b · [UI-272 受检 AV 独立窗口与 RQHost](../../../../auto-ui/docs/plans/archive/272-m35-spark-av-window-and-rqhost.md) | ✅ 已归档（2026-12-19，合入 `auto-ui` `1200e7b7`） | 新增 `auto-ui-tool rqhost [--pipe]`、修复单文件 `bind` 快捷键与 TTC 字体哈希去重（首帧 `~10.3s`→`2.719s`）；Spark X11 独立窗/RQ 双模式键鼠、双实例、`HostLost` EOF 与 Gen 2 关窗全绿，交 `UI-271` 复用 |
| <a id="s2c"></a>S2c · [UI-271 ARM64 A2R 开发整包](../../../../auto-ui/docs/plans/archive/271-m35-spark-a2r-native-package.md) | ✅ 已归档（2026-12-19，合入 `auto-ui` `bb2be5ac`） | 新增 `PackageTarget`（`spark-arm64-dev`）、`ElfAarch64` PIE/`PT_INTERP` 校验、Linux RQ 防递归、三阶段原子回滚与 `launch-dev`；`plan251` 3/3、`plan271` 4/4、只读包 Spark X11 `independent`/`rq` 真窗 `0→1→2`、重开 `0`、`HostLost` `0.008s` 均通过 |
| <a id="s3b"></a>S3b · [Lang-1390 AC 对象与重定位](../../plans/archive/1390-m35-ac-aarch64-object-emission.md) | 已归档（交付 `993cb35f22`） | 5 件 ARM64 对象、6 处 ABS64、双目标缓存及恢复反控。交 [1391](#s3c) 接启动、链接与执行，见[报告](../../reports/plan-1390.md) |
| <a id="s3c"></a>S3c · [Lang-1391 AC 启动与 ELF](../../plans/archive/1391-m35-ac-aarch64-startup-and-elf.md) | 已归档（交付 `e61ba29f2`） | ARM64 Hello、双流、宽退出、陷阱、回收与失败保旧已验，交 S3d，见[报告](../../reports/plan-1391.md) |

**建议分派**　[1407](#s3e) 已核同源语料和 B10。[1412](../../reports/plan-1412.md) 已闭 D-1407-01/02。D4 已按 [1406](#d4) 核原生编译器，S4c 已验 AV 与 POSIX，直接 AC 待解 D-1405-01。

<a id="d-route"></a>

## 1.4 D 路线 · 开发环境迁移

**主办与依赖**　D0～D7 属 M3.5。交接时写 `M3.5-D6` 或正式计划号，避免与 M3 的 D06 发行工作混淆。执行前复核[当前分派](#dispatch)、各仓主检出的最新版和[操作指南](../../guides/m35-spark-execution.md#d-work)。

**交 M4～M13。** D0/D1 交可核对的样本和未覆盖组，D2/D5 交 M4 语言与 UI 入口，D3/D4 交 M6/M7 的 AAC 缺口及宿主证据，D6/D7 交各阶段回签和回退依据。S3/S4、X 线按[能力与采用条件](v06-m4-m13-platforms.md#entry)分别交 ARM64 原生、Windows AMD64 兼容对照和 Linux AMD64 目标证据。后续接力不增加 M3.5 的交付单元，不改变在途主机。

| 路线与计划 | 主办 | 接手条件 | 交付与独立验证 |
|---|---|---|---|
| <a id="d0"></a>D0 · 1392 开发分工与交接 | Spark | 已归档（合入 `e35490e2e`，归档 `e2a94093d`） | 指南 §8 冻结请求、回执、输入和用例集摘要。两端同版 ace-syntax 均 175/175，供 D3/D6 复用 |
| <a id="d1"></a>[D1 · 1393 固定组平台审计](../../plans/archive/1393-m35-fixed-group-platform-audit.md) | Spark | ✅ 已归档（2026-12-19，合入 `f4dd1600c`） | `scripts/m35_group_audit.py`（只读审计/diff/回执校验）+ `test_m35_group_audit.py` 7/7；173 组全分母（`candidate_runnable` 43、`mixed_split_required` 105、`platform_exclusive` 15、`unknown` 10），交 D2/D3/D6 切片；Spark 实跑 `ace-syntax` 175/175、`ace-spark-av` 4/4；Windows 回执已由 1392 记录，D1 工具验收通过，跨机摘要按 D0 定稿核对 |
| <a id="d2"></a>D2 · 1394 语言开发试点 | Spark | 已归档（Spark `2a482ac02`） | 复用 D0/D1、1381 和 1383 的入口。前端、语义、降层及真实 AV/A2R 的采用范围按本案 §9 复核，1394-r02 的同版 Windows 结果交 W1，归档不等于 Windows 通过 |
| <a id="d3"></a>[D3 · 1395 AAC 通用开发](../../plans/archive/1395-m35-aac-portable-development.md) | Spark | ✅ 已归档（2026-12-19，实现 `2284aa151`） | `ace-aac` 28、`ace-aac-frontend` 4、`ace-aac-incremental` 22 例通过，见[报告](../../reports/plan-1395.md)。Windows 已早验 54/54，正式回签待冻结。D4 已接 Host 文件服务、Bridge 域拒绝、CTE 和 Gen1 worker 构建问题 |
| <a id="d4"></a>[D4 · 1406 AAC 原生 Host 和 Bridge](../../plans/archive/1406-m35-spark-aac-native.md) | Spark | 已归档（实施 `628c19f2a`） | 原生 Auto 客户端 CT 7，Gen1 标量源经 ABC、对象和静态 ELF 实跑。错架构、服务拒绝与恢复见[报告](../../reports/plan-1406.md)。Windows 保留 PE 对照，M7 接完整自举 |
| <a id="d5"></a>[D5 · UI-275 普通组件与应用](../../../../auto-ui/docs/plans/archive/275-m35-spark-first-ui-components.md) | Spark | 已归档 `3a1eeb0d`，实现 `ea6b888b` | [D5 报告](../../../../auto-ui/docs/reports/plan-275.md)分列三端动作、版本、限制。W3a 补原生 100%，W3b 核来宾真实鼠标与现场差额 |
| <a id="d6"></a>[D6 · 1396 Windows 按需回归](../../plans/archive/1396-m35-windows-targeted-regression.md) | Windows | 已归档（2026-12-19，合入 `b37c75fa41`） | [一次性入口](../../../scripts/m35_windows_regression.py) 仅接获准的 `ace-syntax`。请求与回执 v1 在 `8c61504fa5` 两端实跑 180/180，Spark 按原件复核。其他组保留 D0 手工交接，详见[报告](../../reports/plan-1396.md) |
| <a id="d7"></a>[D7 · 1409 默认入口与回退](../../plans/archive/1409-m35-spark-defaults-and-rollback.md) | Spark，Windows 对照 | 已归档 7/7，复核 D2～D6 和 [1408](#s5c) 同版记录 | 五类场景均保留原入口，篡改拒收及回退演练见[报告](../../reports/plan-1409.md) |

**执行顺序**

1. 从[语言仓归档目录](../../plans/archive/)核 `1392-m35-spark-first-development-handoff.md`、`1393-m35-fixed-group-platform-audit.md` 和 `1394-m35-language-spark-development.md`。旧树若仍显示待回执，先核对应归档提交，避免重复执行。
2. 1395 与 1396 均已归档。先核本期实际采用版本。D6 只接获准的 ace-syntax，W 线可独立执行。
3. UI-275 按归档保留 Windows 原生 175% 和兼容轮。Aunix COSMIC 150% 已验三轮独立窗与重开，按钮走控件路径、方向键经 Wayland。真实鼠标、系统安装及受影响的新版本按 W3b 补验，未确认的清理按原案核实。
4. D4 和 D7 已交付。S3e 的后端比较、S5c 的容量调查和 D7 的采用决定分别记账。

**共享写入。** 1392 管交接和指南公共段，1393 管盘点工具与分类，1394 管通用组的试点，1395 管 AAC 夹具与试点，1396 管 Windows 本地请求入口。每案优先独立文件，`scripts/test-groups.toml` 与 `scripts/fixed-tests.py` 如确需修改，先与原负责人核窗口，1393 → 1394 → 1395 → 1396 依次合入并重取静态分母，未改共享文件者无须串行。UI-275 只写 UI 仓，避开 X3/X4 包装和 S2 运行时主写文件。

<a id="s4d"></a>

## 1.5 S4d · [1397 Spark 制备 x86-64 Aunix 完整语言与标准库验收包](../../plans/archive/1397-m35-spark-aunix-language-bundle.md)

**已归档，12/12。** [报告](../../reports/plan-1397.md)与[复审](../../reviews/plan-1397.md)绑定 `619b02003a` 同版制备、`b7d8700659` 离线核验。两端各 2059 PASS、115 具名 SKIP、0 未决 FAIL，标准库另有 17/17。S /2 文件模式和首次 torch 超时均有原件及同包重放记录。已通过的语言包可优先在 Spark 制备，执行仍在 Aunix。原 Windows 入口保留，正式通道、发行和图形验收单列。详见[执行指南](../../guides/m35-spark-execution.md#s4d-bundles)。

1377 r5 的校准量为 12 批、821 个语言用例、2174 个声明格（2059 通过、115 具名跳过）及独立 17 个标准库格，见[交付报告](../../reports/plan-1377.md)。清理后的旧材料不能作输入。D6 只管获准的 Windows 定向回归。X0 管通道，S4d 独立验完整语言包，S4e 独立验桌面发行包。

<a id="batch3"></a>

## 1.6 本批四案 · 双端启动和交接

**四案互不要求先归档。** W 表示 Windows 侧职责，S 表示 Spark 主办。除 OS-100 发行仓实际交付及明确阻塞事项，Windows 对照转入集中验收。先读对应计划 §4～6、§8、§9，再按下表接手。

| 计划与负责人 | 第一步可以并行做 | 何时进入后续步骤 | 交付给谁 |
|---|---|---|---|
| <a id="s2d"></a>[UI-277 · S2d Counter 四格](../../../../auto-ui/docs/plans/archive/277-m35-spark-counter-four-modes.md) · Spark UI | 已归档（合入 `997a13b3`） | [实测报告](../../../../auto-ui/docs/reports/plan-277.md)记录 X11 四格三轮、双开、失联恢复和共用缓存错件 | S2e 接组合方法，OS-101 接场景模板，W3a/b 按影响复验。Counter 仍为平台样本 |
| <a id="s4a"></a>[Lang-1398 · S4a 动态 FFI](../../plans/archive/1398-m35-linux-ffi-scalar-provider.md) · Spark AV | 已归档（交付 `04a7dff7b`） | AAPCS64 受检 Auto 调用和 C↔Rust 实测。GNU x64 待 OS-102 V-09，Win64 DLL 由 W2 核过 6 项，待冻结 | 1403 已验 Small3 和聚合返回，1405 已验回调与异步。未扩槽 |
| <a id="s4e"></a>[OS-100 · S4e 桌面发行候选](../../../../auto-os/docs/plans/archive/100-m35-aunix-desktop-release-adoption.md) · Spark OS + W 发行 | r4 已归档（合入 `1c17c41`，归档 `91adb16`） | [交付报告](../../../../auto-os/docs/reports/plan-100-delivery.md)记录 H2 两代、H3 实际输出、16 格预检及故障恢复 | OS-102 已交 H4。D04 已归档，D06 核实际采用版本 |
| <a id="s5a"></a>[OS-101 · S5a 全产品清单](../../../../auto-os/docs/plans/archive/101-m35-linux-product-inventory.md) · Spark OS | 已归档（合入 `8f5e1d6`，归档 `42d2fb2`） | 9/9 专测通过。未检出项、AutoEdit 与 AutoShell 候选独立记录 | 首发五款交 S5b 补验，非首发应用移交 M8 完成后 |

**本批原始分派（历史）**　OS-101 已归档。后续领取按[当前分派](#dispatch)，表内任务编号只表示原案内顺序。

| 可用 Spark 实施位 | 建议顺序 |
|---|---|
| 1 个 | 先冻结 OS-101 的输入，同时收 OS-100 H1。UI-277 已结束真窗占用。已约定的 Nix/VM 窗口优先供 OS-100 |
| 2 个 | 一位接 UI-277 结果做 OS-100，另一位复用 OS-101 与 1403 的结果准备交接。两位先交输入，等待阶段可穿插各自下一案的准备 |
| 3～4 个 | UI-277 已交付，OS-100、OS-101 按需分工，第四位可按 1398、1403、1405 交接核验 ABI |

**共用窗口**　Spark 的 X11 真窗与 Windows 侧的现场验收可跨机并行。Aunix 上的 1397 全批、OS-102 接收的 1398 GNU 专项及 OS-100 发布/回退分时。UI-277 若影响发行路径，Wayland 对照排入 W 阶段。Nix 构建机、Spark 制备机和真实执行机均需具名。

<a id="w-route"></a>

## 1.7 W1～W4 · 本期两端迁移与过渡签收

[Design 83](../83-spark-native-linux-and-arm64.md#windows-acceptance) · [来源计划登记模板](../../guides/m35-spark-execution.md#w-handoff) · [后续里程碑](v06-m4-m13-platforms.md#windows-acceptance)

M3.5-W 复用 W1、W2、W3a，M3.5-A 由 W3b 负责。各端验收均从同一组冻结提交起步。1397 与 OS-100 取得的同版结果优先复用。W4 本期保留，M4～M8 仅在 Spark 签收，M8.5 统一迁移，M9～M13 每期两份计划交联合签收。

**本期结果**　1401 已完成 W4 签收。下表按原交付职责保留验收要求，1420 已复核候选换版及原始分线，按实际键去重。

| 责任计划 | 立即准备 | 候选冻结后必须交付 |
|---|---|---|
| <a id="w1"></a>[W1 · Lang-1399](../../plans/archive/1399-m35-windows-language-aac-acceptance.md) | 语言前端、语义、标准库、AV/A2R、AAC 可移植、固定组与工具。核 1394-r02、1395、已有 D0/D1 及 1396 的可复用证据 | 按组和真实消费者核覆盖，逐项给来源、预期、执行数、差额、旧版与复验。原生链交 W2 |
| <a id="w2"></a>[W2 · Lang-1400](../../plans/archive/1400-m35-windows-native-abi-acceptance.md) | 1385、1390/91、1398、Spark 1403～1406 和 Windows 1402、1414～1417。按实际采用版本复查 ABI、原生 AAC 和 COFF 恢复 | Win64 ABI、PE/COFF、DLL、缓存、恢复及错目标拒绝。Windows 只验本机，Aunix 结果另列 |
| <a id="w3"></a><a id="w3a"></a>[W3a · UI-278](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md) | UI-275、UI-277、OS-100/101 及已归档的共享 UI/工具触面，后续补 S2e、S5b | Windows 组件、输入、窗口、桌面、应用清单、安装与回退。Linux 专项说明不适用依据，缺 Windows 覆盖要具名 |
| <a id="w3b"></a>[W3b · OS-102](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md) | 集中接 1390/91 旧 ELF 与 1404 静态运行库、1398、1403、1405 SysV、1397 语言实测、UI-275/277、OS-100 H3、OS-101 及后续交付 | x64 收件、命令与 ABI 分列。真实 COSMIC 核事件、菜单、服务、升级与恢复。H4 交 D04 和 W4 |
| <a id="w4"></a>[W4 · Lang-1401](../../plans/archive/1401-m35-windows-milestone-signoff.md) | 对主线变更、在途、归档、未登记旧案和跨仓输入独立清点，给 W1～W3 分配唯一责任 | 核每个检查的冻结身份、实际终态、复用依据、变更影响和回退。分别签 Windows 与来宾 x64 命令、ABI、GUI，交 S5d 联合签收 |

**四类处理。** 普通待验随 Git 交接。共享格式、ABI、安装与数据风险优先早验。Windows 生产任务和双端交付照原计划。已证实影响来源案承诺的回归先修复。普通待验不会阻塞 Spark 归档，缺项、未解决失败和未获证据的必验项会阻塞 W4。已归档案在 W 计划补证或关联修复，不重开。

**当前交接**　1394 的合入提交 `6f30838737` 对应 `1394-r02`，旧 r01 仅供调查。1395 以 Spark 归档为准。1396 只证明指定语法组实跑，W1 仍核原请求身份及用例差额。1397 双端制备已核验。OS-100 已交 H1～H3，OS-102 已交 H4。

**[Windows 修复案编号对照](../../plans/archive/1401-m35-windows-milestone-signoff.md)**　Spark 的 1403～1406 仍对应 S4b、S3d、S4c、D4。Windows 原 1403～1406 依次改为 [1414 CT 分页同步](../../plans/archive/1414-aac-ct-driver-paged-sync.md)、[1415 AAC 语法和准入](../../plans/archive/1415-aac-windows-grammar-and-contract-parity.md)、[1416 基线身份](../../plans/archive/1416-aac-baseline-identity-reconciliation.md)、[1417 Win64 COFF 恢复](../../plans/archive/1417-win64-coff-uninitialized-section-restore.md)。历史提交、工作树路径和原始检查键按原号、完整文件名与提交核对。

**两端交接**　[PLAN-1410 · Web 列表](../../plans/archive/1410-web-lib-list-terminal.md) 已收 Windows 同版 718/718 和 66/66 并完成归档（报告见 [plan-1410.md](../../reports/plan-1410.md)），Windows 本机清理与十号批次由 Windows 承接。[PLAN-1413 · 后端](../../plans/archive/1413-m35-spark-a2r-app-backend-stdlib.md) 已归档 6/6，1413-W 由 1399、1400 接收。UI-283～285 已归档。

**W4 历史分派**　原 210 键经增量 04、05、06、07、08 依次扩至 220、226、236、238、271。增量 06 中 7 个键仍按 Windows 旧号引用 1414、1415 的计划文件。W1 取增量 05 原表及 06 的第二版更正表，W2 取 06 的第二版早验表。T-03 冻结前须按新旧编号和实际提交核对两端增量，包括 Spark 新交付、1417 修复与共享输入，不能把旧候选的结果直接计入同版签收。

**本轮交接**　[1401 §9](../../plans/archive/1401-m35-windows-milestone-signoff.md) 增量 21 的 274 键中，221 通过、53 已批准不适用。原 W3a 的 15 个待验键已闭项，原复审豁免和债务仍可追溯。[1420 已接收并核对换版差额](v06-m3-m35-execution.md#win-start)。

<a id="local-linux"></a>

## 1.8 L 路线 · Spark 本地 Linux 验证

L1 已在 Spark 解锁的本地 X11 会话验收。按 [Weston 指南](../../../../auto-ui/docs/guides/spark-weston.md)重建隔离环境，先核桌面身份、套接字和真正建窗的进程，再核业务输入与恢复。L2 已在 Spark 单独验证来宾系统。

| 计划 | 前置与实施 | 交付和限制 |
|---|---|---|
| <a id="l1"></a>[L1 · UI-279 Weston](../../../../auto-ui/docs/plans/archive/279-m35-spark-nested-weston.md) | 已归档（合入 `180c822e`）。使用 Weston 13、Pixman 与 tiny-skia。Counter 独立窗 A、B、恢复 A 首次点击后分别为 1、2、1，恢复的 9 帧像素一致。RQ 焦点切换、缩放重绘和正常关闭均通过 | 错误 socket 拒绝、合成器中止后重开及原 X11 恢复已验。键鼠事件限定在本轮 Xephyr 测试显示，未验硬件加速或来宾 |
| <a id="l2"></a>[L2 · OS-103 ARM64 来宾](../../../../auto-os/docs/plans/archive/103-m35-aunix-arm64-kvm-feasibility.md) | 已归档（合入 `01350de`）。实测 KVM、NixOS、COSMIC 1.2.0 和原生 Wayland，llvmpipe 软件渲染。原 Counter 直接启动缺库，进程内追加 Wayland、libxkbcommon 后两次冷启和一次重开均为 0→1→2→0 | [交付报告](../../../../auto-os/docs/reports/plan-103-delivery.md)交 S5c/d，建议仅用于单应用诊断。不能签 H3/H4，保留 x64 发行和真实产品窗口验收 |

UI-277、S2e 和 S5b 可在已验范围内复用 L1 结果。L2 交可复核的可行性结论，不承诺 ARM64 正式发行或图形加速。前置未获授权、缺窗口或没有实测保留待验，不伪造技术否决，也不阻塞原 x64 路线。S5d 记录结果与未覆盖项，不以成功移植为前提。

<a id="later"></a>

## 2. 首发应用、容量评估与后续交付

**2026-12-20 交付状态。** 原列为草案的三份产品计划及 1408、1409 均已归档。产品分案记录各自实际覆盖，S5b 汇总、Windows 与 Aunix 验收、S5d 联合签收分别核对。

<a id="s5b"></a>

### S5b 首发产品分工

[OS-101 应用清单](../../../../auto-os/docs/reports/m35-linux-product-inventory.md)固定五款首发。C03 复用 [Notes-009](#s2e) 已验部分，另核产品修复与 OS pin、主题和设备差额。C05 由 [TERM-029](../../../../auto-term/docs/plans/archived/029-m35-spark-linux-terminal.md) 独立承接，已归档 8/8（`0c649c0`），仅验 Spark 开发包和终端交互。[UI-280](../../../../auto-ui/docs/plans/archive/280-spark-terminal-delivery.md) 是其窗口和侧车支撑案，不另计交付单元。下列三案补齐其余首发的责任入口。首发仍须逐款验收，编辑阅读、媒体、工具等非首发入口在 M8 完成后另分批。

| 优先级与计划 | 主办与开工输入 | 交付判据 |
|---|---|---|
| P0 · [LAUNCHER-004](../../../../auto-launcher/docs/plans/archive/004-m35-spark-launcher.md) ✅ 已归档 7/7 | [报告](../../../../auto-launcher/docs/reports/plan-004.md) · [SD-01](../../../../auto-launcher/docs/specs/launcher/spark-desktop-activation.md) · `ace_acceptance` 7/7、V-01～V-04、`av-independent`/`av-rq`（`host_channel_wired: false`）通过 | UI-285 已验编译。[Launcher-005 · C06](../../../../auto-launcher/docs/plans/archive/005-m3-launcher-activation-and-refresh.md) 核 A2R 两窗内业务、启动反馈、聚焦与 XDG 历史，复核卸载刷新 |
| P0 · [Explorer 008](../../../../auto-explorer/docs/plans/archive/008-m35-spark-file-manager.md) ✅ 已归档 7/7 | [报告](../../../../auto-explorer/docs/reports/plan-008.md) · [SD-01](../../../../auto-explorer/docs/specs/spark-file-operations.md) · 经 `PLAN-1411`、`PLAN-282`、`PLAN-1412` 解除前置后，`ace_acceptance` 4/4、`manifest-selftest`、`av-independent`、`av-rq`（`rq08`、`adopted=true`、`listener_gone=true`、`av_tick_status="ok"`、`tick_mismatch=null`）及 `v01`–`v05` 全部通过（含符号链接删除守卫、205 项复制对账、缺 `AUTO_GET_DAEMON` 降级） | UI-285 已验编译。[Explorer-009 · C04](../../../../auto-explorer/docs/plans/archive/009-m3-explorer-a2r-file-flows.md) 核 A2R 两窗内业务、权限、冲突取消、快捷键与真实文件关联 |
| P1 · [设置中心 OS-017](../../../../auto-os-config/docs/plans/archive/017-m35-spark-settings.md) ✅ 已归档 7/7 | [报告](../../../../auto-os-config/docs/reports/plan-017.md) · [SD-01](../../../../auto-os-config/docs/specs/spark-settings-persistence.md) · `ace_acceptance` 4/4、`backend-only`、`av-independent`、`av-rq`（`rq17`，记录 107 字符 `sun_path` 上限）通过 | UI-285 已验编译。[Config-018 · C07](../../../../auto-os-config/docs/plans/archive/018-m3-settings-persistence-and-pty.md) 核 A2R 两窗内业务和多 Store 恢复，接真实配置服务与 [Term-030 · B08](../../../../auto-term/docs/plans/archived/030-m3-shared-linux-pty.md) 的 PTY |

[OS-105 原始报告](../../../../auto-os/docs/reports/plan-105.md) 对照 29 入口、28 产品，146 行中 48 已验、6 失败、1 阻塞、91 未验。历史结果不改。首发 9 行由 OS-112 复核，另有 Term A2R 换版与独立的来宾验收。2026-12-22 用户指定非首发 89 行在 [M8 完成后](v06-m3-m35-execution.md#after-m8) 处理。

| 首轮计划 | 主办与交接 | 归档状态与后续依据 |
|---|---|---|
| [OS-110](../../../../auto-os/docs/plans/archive/110-m35-spark-window-validation.md) | Spark Linux/ARM64 共用验证工具、五款窗口层、Notes 证据和 Term 重封 | 已归档 6/6，原窗口层 16/20，Term 目录仍需 Linux 复验 |
| [Explorer-018](../../../../auto-explorer/docs/plans/archive/018-m35-spark-window-file-operations.md) | Explorer 第 64、66、70 行，另核第 68 行打开语义 | 已归档 6/6，AV 未闭、A2R-RQ 打开间歇失败 |
| [Launcher-006](../../../../auto-launcher/docs/plans/archive/006-m35-spark-launch-receipts.md) | Launcher 第 75、77、79 行，核真实宿主回执 | 已归档 6/6，第 75、77、79 行有原版回执 |
| [Config-019](../../../../auto-os-config/docs/plans/archive/019-m35-spark-window-settings-pty.md) | Config 第 141、143、145 行，核保存与 PTY | 已归档 6/6，第 141、143、145 行有原版回执 |
| [OS-111](../../../../auto-os/docs/plans/archive/111-m35-aunix-arm64-first-apps.md) | Spark 至 Aunix/ARM64 目标制备与 KVM/QEMU 多应用真实验收，交 S5b-K | 已归档 7/7，原 10 格 A2R 通过、10 格 AV 排除 |

| 本轮计划 | 负责人、输入和范围 | 状态和交付 |
|---|---|---|
| [1445](../../plans/archive/1445-m35-spark-explorer-aac-term-repairs.md) | Spark · 依据 [Explorer-018](../../../../auto-explorer/docs/reports/plan-018.md)、[1419 §6](../../reports/plan-1419.md) 与 [OS-110](../../../../auto-os/docs/reports/plan-110.md) 修复三项 | 已归档 8/8，Explorer 打开与 RQ、AutoTerm 侧车及 AAC 44/44 见[报告](../../reports/plan-1445.md) |
| [OS-112](../../../../auto-os/docs/plans/archive/112-m35-spark-arm64-joint-revalidation.md) | Spark · 按 [OS-111 §6](../../../../auto-os/docs/reports/plan-111.md) 和上述候选核两张 20 格表 | 已归档 8/8，Linux 窗口 20/20，来宾 A2R 10 格通过、AV 10 格排除。两项产品回归与两项来宾限制见[联合报告](../../reports/plan-1420.md) |

**编译与业务分列。** UI-283～285、1413 与 [UI-287](../../../../auto-ui/docs/reports/plan-287.md) 已归档。UI-287 修复 Notes 和 Explorer 离线编译。OS-112 复验 Linux 实窗和来宾业务，来宾 Config 页面内 PTY 通过。[OS-113 §4](../../../../auto-os/docs/reports/plan-113.md) 补齐 Notes 与冻结 Explorer 的来宾业务，保留原小窗裁切与自动化未发出 `xdg-open` 的记录。OS-103 Counter 仅作基准。

<a id="s5c"></a>

### S5c 与 D7

| 优先级与计划 | 前置与范围 | 交付判据 |
|---|---|---|
| P1 · [1408 / S5c](../../plans/archive/1408-m35-spark-capacity-and-coverage.md) ✅ 已归档 8/8 | [报告](../../reports/plan-1408.md) · 174 组、独占冷/热/增量、`ace-syntax` 180/180、`ace-lowering` 12/12、Spark 四组 48/48；缺同版对端权重不发布总体比例 | 已沉淀 SD-01，交 1409 / D7 |
| P1 · [1409 / D7](../../plans/archive/1409-m35-spark-defaults-and-rollback.md) ✅ 已归档 7/7 | [报告](../../reports/plan-1409.md) · 0 项单边改用、5 类均诚实维持原入口；`ace-syntax` 篡改拒收 `rc=2` 与回退 `180/180` 演练通过 | 已沉淀 SD-01，交 S5d |

<a id="s5d"></a>

**[S5d · Lang-1420 联合签收](../../plans/archive/1420-m35-joint-milestone-signoff.md) ✅ 已归档（2026-12-24，有条件联合签收）。** 见[交付报告](../../reports/plan-1420.md)与[独立终审](../../reviews/plan-1420.md)（`pass` 0/7）；四环境核验、`cargo t all` 34/35（`D-BATCH-1419-AAC-ROADMAP-PIN` 闭环）与 M4～M13 采用结论已落盘，签收时登记的 `D-M35-OS112-LAUNCHER-AV`、`D-M35-OS112-CONFIG-A2R-SD03` 已由 OS-113 关闭。`D-BATCH-1420-WEB-SUBSTR-TEST` 已由 [Windows 整批中的 63/63](v06-m3-m35-execution.md#win-followup) 复验关闭。AAC 后续摘要失配由 AACE 研发线处理。

### S 线交付条件索引

| 阶段 | 代号与责任仓 | 交付和进入下一项的条件 |
|---|---|---|
| S2 | [S2d · UI-277](#s2d) | 已交付。Counter 两后端×两模式，样本与增量变体、双实例、失联重开 |
| S2 | <a id="s2e"></a>[S2e · Notes-009](../../../../auto-notes/docs/plans/archived/009-m35-spark-notes.md) | 已归档。产品修复 `d3085c8`，Spark X11 的 AV 与 A2R 各验独立窗和 RQ，另验 HTTP 服务。RQ 使用 wgpu、1280×800。目录、输入与媒体边界见[复跑指南](../../../../auto-notes/docs/guides/spark-notes.md) |
| S3 | <a id="s3d"></a>[S3d · Lang-1404](../../plans/archive/1404-m35-s3d-native-linux-runtime.md) | 已归档。Spark 真进程验证三库、页分配、错误回收和系统 I/O。x86 结构核验通过，Windows 与 Aunix 实机交接见[报告](../../reports/plan-1404.md) |
| S3 | <a id="s3e"></a>[S3e · Lang-1407](../../plans/archive/1407-m35-spark-s3e-arm64-parity.md) | 已归档。ARM64 语言 1979 通过、80 外部接口失败、115 跳过，标准库 12/12。空闲窗口核 1378 的 [B10 ARM 扩展](../../reports/plan-1407.md)，首次失败留档。[1412](../../reports/plan-1412.md) 已闭 D-1407-01/02，余 6 项 CPython 文案差异 |
| S4 | [S4a · Lang-1398](#s4a) | 接 S1 与 1385。FFI-4A.1，目标感知的加载、标量/浮点动态调用与双向 provider |
| S4 | <a id="s4b"></a>[S4b · Lang-1403](../../plans/archive/1403-m35-linux-ffi-aggregate.md) | FFI-4A.2，Spark 受检 C/Rust 按值传参与返回、HFA、间接返回已验，GNU x64 实机见 OS-102，Win64 见 W2 |
| S4 | <a id="s4c"></a>[S4c · Lang-1405](../../plans/archive/1405-m35-linux-ffi-callback-async.md) | FFI-4A.3，Spark AV 回调、POSIX 端口及迟到回收已验。SysV 见 OS-102，Win64 见 W2，直接 AC 受零 CRT 和外部归档限制，见 D-1405-01 |
| S4 | [S4d · Lang-1397](#s4d) | 已归档。Spark 与 Windows 同版独立制备，Aunix 同代实跑，保留 W 回退 |
| S4 | [S4e · OS-100](#s4e) | 接 X4 的 x86-64 GNU 候选、B05 与发行配置，核 Nix 包装前后身份、非图形切换和恢复。实际装载、交互与数据回退归 OS-102。无需等待 S2c 或 S4d。ISO 归发行仓 |
| S5 | [S5a · OS-101](#s5a) | C01 清单按仓、产品和可执行入口去重，接 S2 模板。覆盖首发和其余 Linux 应用，逐项建立责任计划与重验条件 |
| S5 | [S5b · 分产品计划](#s5b) | 核五款首发和适用模式。非首发仅保留原始差额及 M8 后责任归属。 |
| S5 | [S5c · 1408](#s5c) | 已归档。核 174 组与独占计量，缺同版对端权重时不发布总体迁移比例 |
| S5 | [S5d · Lang-1420](#s5d) · Lang、UI、OS、发行仓 | ✅ 已归档（有条件联合签收，[报告](../../reports/plan-1420.md)）；45/45 单元闭项，签收时的三项回归均已复验关闭，原始结果保留 |

**计数**　S0 两项、S1 四项、S2 五项、S3 五项、S4 五项、S5 四项，共 25 项。加 X 线 5 项、D 线 8 项、W 线 5 项、L 线 2 项共 45 项（**45/45 已归档/闭项**）。57 份主线跟踪文件全部归档，M3.5 S5d 有条件联合签收完成。

<a id="writers"></a>

## 3. 与 M3 的共同写入和切换规则

| 写入者 | 文件或边界 | 交接规则 |
|---|---|---|
| [1397 · S4d](#s4d) | `scripts/prepare_ace_linux.py`、`scripts/ace_linux_suite.py` 及原 x86-64 包格式 | 1397 已交付双宿主制备和离线核验，Windows 原命令仍有效。涉及 Native 特性先与 1385/1390 协调，传输工具 1389 已交付 |
| [1398 · S4a](#s4a) | `av-core/src/foreign_exec.rs`、`av/src/foreign_source.rs` 与标量专测 | 接 1385 目标事实，1390 继续主写 Native 注册。更新动态加载时向 1397 交最小复验集 |
| [UI-277 · S2d](#s2d) | Counter 组合检查器、实例与宿主恢复 | 不改公共 Counter 原件。与 UI-275 先交变体与后端版本。若改包或运行时，交 OS-100 复验 |
| [OS-100 · S4e](#s4e) | OS 安装态预检与真实候选，W 维护发行仓接口 | 交 H1～H3，OS-102 接续 H4。UI、Man 产品修复归各仓，D04 独立采用 |
| [OS-101 · S5a](#s5a) | OS 清单生成器、差异测试、产品报告 | 只读 `apps.manifest`、组合 pin 和两端证据，应用改动由各独立仓接手 |
| 1381 | `scripts/fixed-tests.py`、`scripts/test-groups.toml` 及工具定位 | 1377 先交旧入口兼容条件。1380 只量成本，1383/1384 先交需要的程序和样本，新增组由当前写入者一次接纳 |
| 1382 | `crates/av-core/src/platform_io.rs` 及 AV 平台测试 | 与 1385 先核 x86 目标常量的使用者。1370/1372 的 AV 调度和展开保持原分工 |
| 1385 | `crates/native/src/mn_target.rs`、`config.rs` 及缓存 | 保持旧枚举匹配兼容。后续 S3 改发射与运行时。涉及 `lower.rs` 等文件先接 A08 已落主变更 |
| 1373、1374 | 原 FFI 时钟、回调与取消 | S4a～c 复用同源行为，不要求在途 Windows 计划增做 ARM 验收 |
| 1375、1376、1378 | 1375 给公共输入与平台键，1376 签 Windows，1378 签 x86 同源对照 | 1383、1384 先验小样，1407 已补 ARM 对照。各端保留各自执行边界 |
| S3b · Lang-1390 | AC 函数发射、目标对象准入和缓存 | 接 1385，交 1391 已冻结的对象接口和测试目标。Cargo.toml 注册按此顺序 |
| S3c · Lang-1391 | 启动对象、console shim、ELF 链接、审计与执行 | 1390 交公共 emit 接口后接线。保留 1377 的 x86 入口，不改 AV 号表 |
| S2b · UI-272 | 受检 AV 入口、窗口和独立 RQHost 验证 | 接 UI-263 的开发特性，与 UI-261 协调输入文件。UI-271 只消费宿主 |
| S2c · UI-271 | 整包目标、图像校验、开发启动入口 | 复用已交付的 ARM64 开发接口，X3 持有原交叉脚本。Man、OS 的产品改动交责任仓 |
| X0 · Lang-1389 | 已归档，交付 `scripts/aunix_transfer.py`、专测与指南 §6.0，覆盖开发 C、正式 B/A、目标核验、失败恢复与回收 | 复用现有用户服务；B 需环境侧单独受限只读别名，临时验证授权已撤。工具不改网络、密钥或账户。X1 管工具链，X2 管 SDK，X3/X4 管包。1377、1378 保留原路径 |
| X1 · Lang-1386 | 通用 Rust/Zig 目标工具与混合探针 | 独立工具模块。1381 维护固定测试组，1377 保留旧语言包脚本。X1 不改两者入口 |
| X2 · UI-264 | SDK 来源、重建与校验，`prepare_autoui_linux.py` 中的 SDK 取用 | 先交独立 SDK 模块，再交该脚本写入权给 X4。X3 仅调用 SDK 接口 |
| X3 · UI-265 | `build_aunix_a2r_package.py`、单包生成与发布 | 复用 X1 包装与 X2 库，保留 UI-263 桌面特性和 S2c 的 ARM64 目标隔离 |
| X4 · UI-266 | 工具层 `prepare_autoui_linux.py`、批量入口及回退 | 复用 X2 SDK 和 X3 单包接口。AutoMan、OS、Notes 代码由各仓处理 |
| UI-263 | Iced 特性、开发与发行构建配置、后端身份 | UI-261 保留原 Wayland 业务验收。若同改 Cargo.toml 或锁，先同步已采用修订再提交。UI-263 不改发行安装策略 |

<a id="handoff"></a>

## 4. 分段采用

- **可以迁走编译和日常测试**　按 1379、1380、1381 的实际成功范围逐组合迁移。S1 的 AV/A2R 和库测试通过后，新增改动优先在 Spark 重放 Linux 业务，Windows 继续验 Windows。
- **可以迁走应用开发**　对应 S2 场景和后端通过后，应用仓默认在 Spark 开发该路径。按批登记真实包、图形入口、ABI、服务和安装影响，由 A 端集中核对。D04、D06、J02 保留原安装和恢复要求。
- **可以交给指定虚拟机**　X0 复核 C 的受限接入、真实正反控与断线恢复，正式路径在同一候选上实测 B、A，记录各自的真实收件、错误拒绝、恢复与回收。X3、X4 另核实际产品。仅有文件到达不能登记为应用通过。
- **可以迁走 x86 大构建**　X3、X4 通过的候选可先在 Spark 生产。正式语言包由 S4d、正式桌面包由 S4e 各自拿到 Aunix 实跑与恢复结果后再切默认制备宿主。资源超限、结果不一致或缺工具时恢复已验 Windows 路径并记录原因，禁止改包中声明来复用产物。
- **可以切换开发入口**　D7 按职责验已迁组、Windows 回签、业务覆盖、迁移成本与回退能力。Spark 优先分派不变，缺原生能力或尚无可比数据的职责保留原验证机，记录解除条件。

- **可以签收**　先核本期 W4 与 Linux 候选身份。按设计 §6 核完整语料、平台差异、重建与恢复、应用清单和所有必做项。已获准的范围外项目逐项有来源。未执行、条件跳过和未移植保留原义。交 M4～M13 与 v0.6 总验收，ROS2 实板独立。
