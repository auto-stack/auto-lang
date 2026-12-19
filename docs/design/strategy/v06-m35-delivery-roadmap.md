# v0.6 M3.5 · Spark 与 ARM64 联合交付路线

2026-12-19 · r16 · [本地 Linux 两案](#local-linux) · [当前分派](#dispatch) · [Windows 与 Aunix x64 集中验收](#w-route) · [Spark 交接模板](../../guides/m35-spark-execution.md#w-handoff) · [Windows 队列](#windows) · [Spark 队列](#spark) · [交接与并行](#parallel) · [S4d 双端交接](#s4d) · [本批四案](#batch3) · [计划索引](#plans) · [后续立项顺序](#later) · [版本路线](../../roadmap-v0.6.md#v06-m35) · [Design 83](../83-spark-native-linux-and-arm64.md) · [执行指南](../../guides/m35-spark-execution.md) · [M3 联合排期](v06-m3-wave45.md)

**目标**　按 [Spark First](../83-spark-native-linux-and-arm64.md#spark-first) 组织开发。S 线 25、[X 线](#cross) 5、[D 线](#d-route) 8、[W 线](#w-route) 5、[L 线](#local-linux) 2，共 **45 个交付单元，已立项 35 项**（语言仓 21、UI 仓 10、OS 仓 4），另有 10 项待立。X4 有补充计划，共 36 份计划文件。M3 与可选范围单列。

<a id="dispatch"></a>

## 0. 当前分派 · 先按主机选队列

**21 项已归档，14 项未归档。** Windows 主办 5 项草案，Spark 主办 9 项（2 项执行中、7 项草案）。1389 已归档。共 35 个已立项单元，X4 补充案单独计文件。UI-275 保留既有实测，Windows 清理回执待核。1397、OS-100 的 Windows 协作步骤不重复计数。

**2026-12-19 交接基线**　Windows 主检出在 `D:/autostack`，Spark 在 `~/autostack`。auto-lang、auto-ui 用 master，auto-os 用 main。旧检出中的状态保留作历史对照，执行前先核本次实际采用提交和修订。

| 仓库 | Windows 现有记录 | Spark 现有记录 | 接手前核对 |
|---|---|---|---|
| auto-lang | 1385、1389、1396 已归档，1397 T-01～09 已勾选 | 1395 已归档，1390 已接手，1397 H3/H4 已双签 | 保留两案现有实施树。按 1390/1391/1398 r3、1399/1400 r2、1401 r3 执行。Spark 已在 `b724004c3c` 纳入 1385，核专树基面、目标定义和测试后再接 1390 T-02 |
| auto-ui | UI-277 r4、UI-278 r3、UI-279 r1 | UI-275 归档 `3a1eeb0d`，回签 `52902e76` | 不重开来源案，按采用版本复用已验记录。UI-277 接四格和恢复，另交 W3a/b。UI-279 在 Spark 独立实施 |
| auto-os | OS-100/101 r4、OS-102 r2、OS-103 r1 | 早期 `0d30af3` 未含这四份计划 | Spark 接 OS-100 T-02 与 OS-101/103 T-01。Windows 接 OS-100 T-01 和 OS-102 |

**分派边界**　普通案只在 Spark 本机验收，按[交接模板](../../guides/m35-spark-execution.md#w-handoff)登记即可独立复审归档。无需 Windows 同步、Aunix 在线或 SSH。1397 首次制备等价、OS-100 发行包装仍由原案证明。其余 x64 执行和真实桌面集中交 OS-102。Windows 端 W1/W2/W3a 与之并行，1401 对账后交 S5d。

**接手方法**　按本机可用的 Agent 数分配 A、B 等并行任务。同一行的前置条件满足即可接手，无需等上一行结束。点计划号查看交付要求，再按对应计划 §8、§9 核对当前步骤、负责人和冻结提交。执行中的计划由原 Agent 续做。每案只在主办机保留一份可编辑实施树，另一端验证同一候选。进度变化以各仓最新计划及其归档记录为准。

<a id="windows"></a>

### Windows · 本机实施与集中验收分别排期

| 分工与顺序 | 计划 | 现在做什么 | 交付条件与下一步 |
|---|---|---|---|
| Win-A 交接 | [1385 · S3a](#s3a) 已归档 7/7 | 本地 master 已含 `81f8488cfb`。向 Spark 交目标定义、测试和缓存边界，无需重做 T-07 | Spark 取得实际采用版本并核验后，解锁 **1390 T-02、1398 T-03** |
| Win-B 已归档 | [1389 · X0](#x0) 已归档 8/8 | 2026-12-19 工具、46 项专测及真实 B/A/C、坏副本与 v2 恢复、显式换路和回收验收完成；独立复审 pass。临时 B 只读授权已撤，SDK 直送仍待写权限 | 下游 X1～X4 按归档 §9 与指南复用；SDK 反向只签显式 relay 有界；真实传输级断线未注入 |
| 已释放 | [1396 · D6](#d6) 已归档 7/7 | 两端已复核 `ace-syntax` 180/180，清理完成。空出的验证位可先做 W4 范围核对 | 仅复用身份相符的结果，仍须核 1394-r02 及 1395 的其余范围 |
| 原 1377 Agent | [1397 · S4d](#s4d) 协作，进度见 §1.5 | H3/H4 已双签，保留 §9 首差与复验 | 配合 T-10 核原入口与回退，按冻结差额重验 |
| Windows 发行仓 | [OS-100 · S4e](#s4e) 协作，原案 0/10 | T-01 先交 H1 发行配置、锁、目标、回退口径。H2 到位后主写发行仓接入 | 与 Spark T-02 并行。Nix 构建和实际装载交已核 x86-64 环境 |
| W1 | [1399 语言与 AAC](#w1) 0/8 | 现在收 1394-r02 和 1395 等输入 | 冻结后核 W1 覆盖，交 W4 |
| W2 | [1400 Native 与 ABI](#w2) 0/8 | 现在核 1385，对 1390、1391、1398 早验或预约 | 冻结后核 Win64、PE/COFF、DLL、缓存和真实调用 |
| W3a | [UI-278 Windows 原生](#w3a) 0/9 | 先核 UI-275 回执。原生 175% 已验，96 DPI 兼容模式不能抵扣原生 100% | 预约本机窗口，接 UI-277、OS-100/101 和应用输入 |
| W3b · M3.5-A | [OS-102 Aunix Wayland](#w3b) 0/11 | T-01 建表。T-02 接 x64 验收清单并核来宾会话。UI-275 先核六窗证据与指针差额，不等 H3 | T-05～06 接 OS-100 H3 验安装与恢复，交 H4。T-07 逐批接 OS-101、S5b。与 W3a 独立 |
| W4 | [1401 集中签收](#w4) 0/8 | T-01～02 独立建账，先核 1394 等已归档来源 | W1、W2、W3a、W3b 分别签收后核候选及 H4，两种目标的结果交 S5d |

**Windows 排序**　优先交接 1385 的主线版本。1397 按 §9 接后续工作，OS-100 T-01 独立交 H1，不等 1389。1389 已于 2026-12-19 完成并归档。另有验收位时先做 W4 T-01～02，并行准备 W1/W2/W3。冻结后各自补测，W4 复核并交 S5d。只有一个验收位时按 W1 → W2 → W3a → W3b 轮转，已预约的真窗优先。

<a id="spark"></a>

### Spark · 语言、Native、UI 和 Aunix 制备可并行

| 分工与顺序 | 计划 | 现在可做 | 接手条件与下一步 |
|---|---|---|---|
| Spark-A 优先 | [1390 · S3b](#s3b) 已接手 0/7 | 原树续做 T-01，核 ISA、样本和缓存矩阵。可与 1391 的只读调查并行 | **1385 的目标定义和测试已采用**后再改发射与缓存。Windows 兼容性登记 W2。交受检 ARM64 对象、重定位、符号及测试给 1391 |
| Spark-A 接续 | [1391 · S3c](#s3c) 草案 0/7 | 可先查链接器、启动约定和页大小 | 接 1385、1390 采用版本和 1382 平台资料，实跑 ARM64 ELF 后交 S3d。旧 Windows 入口登记 W2 |
| Spark-C 已交付 | [UI-275 · D5](#d5) 已归档 | 保留 Spark 八条序列、Windows 15 窗、Aunix 6 窗的实际范围。收尾记录另核 | W3a 补原生 100%，W3b 核真实指针输入及采用版本差额。UI-277 可独立推进 |
| Spark-B 在途 | [1397 · S4d](#s4d) 执行中，见 §1.5 | 已完成双端制备和逐键核对，保留原树、来宾首败与 §9 离线修复 | T-10 补受影响组与指南，交 OS-102 核同版复用范围，再独立复审 |
| Spark-C 并行准备 | [UI-277 · S2d](#s2d) 草案 0/9 | 同步后接 UI-263/271/272，先核输入、包和无头反控，Spark X11 就绪后跑四格 | UI-275 同源变体可复用。补双实例和 RQ 恢复，交 S2e、OS-101，按影响交 W3a/b |
| Spark-D · FFI | [1398 · S4a](#s4a) 草案 0/10 | 同步后做 T-01、02。1385 采用后做 T-03～05，登记 W2 早验 | Spark 验 AAPCS64，OS-102 集中验 SysV，W2 验 Win64，交 S4b/c |
| Spark · 桌面交付 | [OS-100 · S4e](#s4e) 草案 0/10 | 同步后做 T-02 核 X4 和 B05，接 W 的 H1 后冻结 H2 | 接发行仓包装后的 H3，SSH 核闭包与非图形拒绝。非图形切换和双份交接后可归档。现场 H4 归 OS-102，未签不得发行采用 |
| Spark · 应用盘点 | [OS-101 · S5a](#s5a) 草案 0/9 | 同步后从 C01 和当前登记做 T-01，无需桌面、Nix 或全量应用安装 | 独立复算后交 W3 对账，按实际证据补 UI-277/OS-100，未交项明确待验，交 S5b |
| Spark · 本地窗口 | [UI-279 · L1](#l1) 0/9 | 同步后核 UI-275 的干净输入和授权桌面，先查已有 Weston | 与 UI-277 分树，键鼠错峰。交本地 Wayland 验证入口 |
| Spark · 来宾可行性 | [OS-103 · L2](#l2) 0/11 | 与 L1 并行查发行仓、KVM、Nix 和磁盘。无需等待 L1 | 独立配置启动 ARM64 来宾，先串口再 COSMIC 与原生包，结论交 S5d |

**Spark 排序**　保留 1390、1397 两棵在途树。1390 → 1391，1397 按 §9 续做，等待期间可推进独立案。有一名新增执行者先做 L1，再做 L2。有两名可并行起步，UI-277 与 L1 错峰操作，L2 重构建与语言全批错峰。1398、OS-101 独立，OS-100 T-02 与 Windows H1 并行。

<a id="parallel"></a>

### 两端交接与并行边界

| 可以并行 | 需要排队或复核的部分 |
|---|---|
| 1390 准备、1391 调查，另行推进 D、X 线 | 公共目标、发射与 Cargo 注册按 **1385 → 1390 → 1391** 交接。下游核采用提交及相应测试，详见[文件分工](#writers) |
| 1397 与 D6 的交接 | [D0 人工回签](../../guides/m35-spark-execution.md#d-work)仍可用。1397 与 Native 线协调 Cargo 特性，固定组配置和脚本按 [D 线顺序](#d-route)合入。X1 公共接口变更需核原 UI 消费者 |
| UI-277 和 W3a/b 可分别准备 | 以 UI-275 的已归档候选为起点。双实例与断连由 UI-277 独立验证，真窗预约错峰。跨案复用先核版本、输入与判据 |
| OS-100 与 OS-101 可并行 | OS-100 主写安装态检查，OS-101 只读组合、维护清单工具。OS-101 不改 gitlink 或发行配置。D04 与 OS-100 同改发行属性时先交采用版本 |
| 1398 与 1390、1397 可分树开发 | 1398 主写 AV 调用和 provider 加载，1390 管 Native，1397 管语言包。涉及同一 Cargo 配置或锁文件时指定单一写入者，按采用提交复验真实消费者 |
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

## 1.2 按主办机查找 35 项已立项交付

[当前分派](#dispatch)给出先后顺序。Windows 主办 8 项，Spark 主办 27 项，含 X4 补充案共 36 份计划。Aunix 提供 SDK 来源和 x86-64 目标验收。进度回填各仓主检出。

| 主办机 | 路线 | 已归档，可按范围复用 | 继续执行或待接手 |
|---|---|---|---|
| Windows | S、X、D | [1385](#s3a)、[1389](#x0)、[1396](#d6) | — |
| Windows | [W 集中验收](#w-route) | — | [1399](#w1)、[1400](#w2)、[UI-278](#w3a)、[OS-102](#w3b) → [1401](#w4) |
| Spark | S0、S1 基础 | [1379](#s0a)、[1380](#s0b)、[1381](#s1a)、[1382](#s1b)、[1383](#s1c)、[1384](#s1d) | — |
| Spark | [S2、S3 原生开发](#batch2) | [UI-263](#s2a)、[UI-272](#s2b)、[UI-271](#s2c) | [UI-277](#s2d) 与 [1390](#s3b) → [1391](#s3c) 并行 |
| Spark | [X 交叉制备](#cross) | [1386](#x1)、[UI-264](#x2)、[UI-265](#x3)、[UI-266 及 Notes 补充 UI-276](#x4) | — |
| Spark | [D 开发迁移](#d-route) | [1392](#d0)、[1393](#d1)、[1394](#d2)、[1395](#d3)、[UI-275](#d5) | — |
| Spark | S4 语言和桌面交付 | — | [1397](#s4d)、[1398](#s4a)、[OS-100](#s4e) |
| Spark | S5 应用覆盖 | — | [OS-101](#s5a) |
| Spark | [L 本地 Linux](#local-linux) | — | [UI-279](#l1)、[OS-103](#l2) |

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
| <a id="s3b"></a>S3b · [Lang-1390 AC 对象与重定位](../../plans/1390-m35-ac-aarch64-object-emission.md) | 核 Cranelift 特性、最小样本与对象缓存限制 | 接 Windows 主办的 1385，验受检 AArch64 对象、跨单元导入和缓存，交 1391。仅生成对象不能签可执行 |
| <a id="s3c"></a>S3c · [Lang-1391 AC 启动与 ELF](../../plans/1391-m35-ac-aarch64-startup-and-elf.md) | 核旧 x86 支持对象和 Spark 上可用的 GNU 风格链接器 | 接 1390 的目标对象和 1382 的平台资料，Spark 实跑 Hello、双流、宽退出和陷阱，交 S3d |

**建议分派**　两端已合并 1385，Spark 核实际专树后按 1390 → 1391 推进，1398 可并行。UI-275 和 S2d 按各自范围复用 UI-271、UI-272 的已验入口。

<a id="d-route"></a>

## 1.4 D 路线 · 开发环境迁移

**主办与依赖**　D0～D7 属 M3.5。交接时写 `M3.5-D6` 或正式计划号，避免与 M3 的 D06 发行工作混淆。执行前复核[当前分派](#dispatch)、各仓主检出的最新版和[操作指南](../../guides/m35-spark-execution.md#d-work)。

**交 M4～M13。** D0/D1 交可核对的样本和未覆盖组，D2/D5 交 M4 语言与 UI 入口，D3/D4 交 M6/M7 的 AAC 缺口及宿主证据，D6/D7 交各阶段回签和回退依据。S3/S4、X 线按[能力与采用条件](v06-m4-m13-platforms.md#entry)分别交 ARM64 原生、Windows AMD64 兼容对照和 Linux AMD64 目标证据。后续接力不增加 M3.5 的交付单元，不改变在途主机。

| 路线与计划 | 主办 | 接手条件 | 交付与独立验证 |
|---|---|---|---|
| <a id="d0"></a>D0 · 1392 开发分工与交接 | Spark | 已归档（合入 `e35490e2e`，归档 `e2a94093d`） | 指南 §8 冻结请求、回执、输入和用例集摘要。两端同版 ace-syntax 均 175/175，供 D3/D6 复用 |
| <a id="d1"></a>[D1 · 1393 固定组平台审计](../../plans/archive/1393-m35-fixed-group-platform-audit.md) | Spark | ✅ 已归档（2026-12-19，合入 `f4dd1600c`） | `scripts/m35_group_audit.py`（只读审计/diff/回执校验）+ `test_m35_group_audit.py` 7/7；173 组全分母（`candidate_runnable` 43、`mixed_split_required` 105、`platform_exclusive` 15、`unknown` 10），交 D2/D3/D6 切片；Spark 实跑 `ace-syntax` 175/175、`ace-spark-av` 4/4；Windows 回执已由 1392 记录，D1 工具验收通过，跨机摘要按 D0 定稿核对 |
| <a id="d2"></a>D2 · 1394 语言开发试点 | Spark | 已归档（Spark `2a482ac02`） | 复用 D0/D1、1381 和 1383 的入口。前端、语义、降层及真实 AV/A2R 的采用范围按本案 §9 复核，1394-r02 的同版 Windows 结果交 W1，归档不等于 Windows 通过 |
| <a id="d3"></a>[D3 · 1395 AAC 通用开发](../../plans/archive/1395-m35-aac-portable-development.md) | Spark | ✅ 已归档（2026-12-19，实现 `2284aa151`） | `ace-aac` 28、`ace-aac-frontend` 4、`ace-aac-incremental` 22 例通过，见[报告](../../reports/plan-1395.md)。Windows 同版回签待验。D4 接 Host 文件服务、Bridge 域拒绝、CTE 和 Gen1 worker 构建问题 |
| <a id="d4"></a>D4 · AAC 原生 Host 和 Bridge，待立项 | Spark | D3 和 S3c 可先核最小进程，运行时接 S3d，涉及 FFI 再接对应 S4 项 | 从 ARM64 ELF 启动、host、桥接、CTE 到真实 Gen1 最小输入，核错架构和服务拒绝。Windows 保留 PE 对照。M7 完成三代与完整认证 |
| <a id="d5"></a>[D5 · UI-275 普通组件与应用](../../../../auto-ui/docs/plans/archive/275-m35-spark-first-ui-components.md) | Spark | 已归档 `3a1eeb0d`，实现 `ea6b888b` | [D5 报告](../../../../auto-ui/docs/reports/plan-275.md)分列三端动作、版本、限制。W3a 补原生 100%，W3b 核来宾真实鼠标与现场差额 |
| <a id="d6"></a>[D6 · 1396 Windows 按需回归](../../plans/archive/1396-m35-windows-targeted-regression.md) | Windows | 已归档（2026-12-19，合入 `b37c75fa41`） | [一次性入口](../../../scripts/m35_windows_regression.py) 仅接获准的 `ace-syntax`。请求与回执 v1 在 `8c61504fa5` 两端实跑 180/180，Spark 按原件复核。其他组保留 D0 手工交接，详见[报告](../../reports/plan-1396.md) |
| <a id="d7"></a>D7 · 成本复核与默认入口切换，待立项 | Spark，Windows 对照 | D2～D6 分项交数据，与 1380、S5c 共用同版结果 | 按场景核等价、资源成本、实际迁移量和回退演练，明确推荐入口、例外与复核触发。无同口径数据保留原路径 |

**执行顺序**

1. 从[语言仓归档目录](../../plans/archive/)核 `1392-m35-spark-first-development-handoff.md`、`1393-m35-fixed-group-platform-audit.md` 和 `1394-m35-language-spark-development.md`。旧树若仍显示待回执，先核对应归档提交，避免重复执行。
2. 1395 与 1396 均已归档。先核本期实际采用版本。D6 只接获准的 ace-syntax，W 线可独立执行。
3. UI-275 按归档保留 Windows 原生 175% 和兼容轮。Aunix COSMIC 150% 已验三轮独立窗与重开，按钮走控件路径、方向键经 Wayland。真实鼠标、系统安装及受影响的新版本按 W3b 补验，未确认的清理按原案核实。
4. D3 给出 Host/Bridge 证据且 S3c 可启动后再细分 D4；D7 等 D2～D6 有可比较结果再立项。D4/D7 本批不取号。S3e 的后端比较、S5c 的容量调查和 D7 的采用决定分别记账。

**共享写入。** 1392 管交接和指南公共段，1393 管盘点工具与分类，1394 管通用组的试点，1395 管 AAC 夹具与试点，1396 管 Windows 本地请求入口。每案优先独立文件，`scripts/test-groups.toml` 与 `scripts/fixed-tests.py` 如确需修改，先与原负责人核窗口，1393 → 1394 → 1395 → 1396 依次合入并重取静态分母，未改共享文件者无须串行。UI-275 只写 UI 仓，避开 X3/X4 包装和 S2 运行时主写文件。

<a id="s4d"></a>

## 1.5 S4d · [1397 Spark 制备 x86-64 Aunix 完整语言与标准库验收包](../../plans/archive/1397-m35-spark-aunix-language-bundle.md)

**1397 已合入 `3039b7269` 并归档，11/12，清理回执待核。** H3/H4 均已签收。原制备 `619b02003a` 和离线对账 `b7d8700659` 的采用关系见[交付报告](../../reports/plan-1397.md)。[执行指南 §10](../../guides/m35-spark-execution.md#s4d)保留双端命令与回退。 前置 [1377 r5](../../plans/archive/1377-m3-aunix-language-and-stdlib.md)、[1381](#s1a)、[1386](#x1) 均已交付。W 是 Windows 原 1377 Agent，S 是 Spark 的实施 Agent。只有 S 写实施代码并回填 §9，W 以同版只读验证树独立核对。无需等待 ARM64 Native 或 UI 全线收尾。

| 顺序 | Windows · W | Spark · S | 放行条件 |
|---|---|---|---|
| 1 · 已交 H1 | T-01 从 1375、1377 和规范重建批次、标准库五例与预期，交 H1 | T-02 查工具和 Aunix 代际，独立测 musl、GNU、两个 linker。T-03 接宿主适配 | 两端先核候选含 1377 r5。T-02 不等 H1，T-04 接 H1 和 T-03 |
| 2 · 先验小包 | 接 H2 冻结提交与输入，按旧入口制备 pilot | T-04 接 /3、/4、provider，T-05 交 H2 并制备 pilot | Aunix 核公共阶段与 1078、1085，错件须拒绝，双端通过再做全量 |
| 3 · 两机制备，目标串行 | T-06 从同一源码独立制备 W 包，逐批给出外部摘要 | T-07 独立制备 S 包。T-08 接 H3 每对同批候选，发起 Aunix 串行验证 | 两包逐项核来源、目标、期望与真实结果。每对可提前验证，不等所有批齐 |
| 4 · 独立核对与交付 | T-09 复算 H4 原始回执，核逐键差异、成本和 W 回退 | T-10 关差异、补指南与测试，T-11 独立复审，T-12 合入归档 | 同量对照、失败恢复、冻结并集和两端回签齐全，方可按范围采用 |

1377 r5 的校准量为 12 批、821 个语言用例、2174 个声明格（2059 通过、115 具名跳过）及独立 17 个标准库格，见[交付报告](../../reports/plan-1377.md)。清理后的旧材料不能作输入。D6 只管获准的 Windows 定向回归。X0 管通道，S4d 独立验完整语言包，S4e 独立验桌面发行包。

<a id="batch3"></a>

## 1.6 本批四案 · 双端启动和交接

**四案互不要求先归档。** W 表示 Windows 侧职责，S 表示 Spark 主办。除 OS-100 发行仓实际交付及明确阻塞事项，Windows 对照转入集中验收。先读对应计划 §4～6、§8、§9，再按下表接手。

| 计划与负责人 | 第一步可以并行做 | 何时进入后续步骤 | 交付给谁 |
|---|---|---|---|
| <a id="s2d"></a>[UI-277 · S2d Counter 四格](../../../../auto-ui/docs/plans/277-m35-spark-counter-four-modes.md) · Spark UI | T-01 核 A/B 与依赖，登记 W3 独立对照。T-02 制备与 T-03 检查器并行 | T-04 先 AV 再 A2R，各做 independent/rq，三轮 12 项观察。T-05 双开、T-06 失联重开错峰，T-07 核 Linux 结果与交接 | S2e 接组合方法，OS-101 接场景模板。Counter 仍为平台样本 |
| <a id="s4a"></a>[Lang-1398 · S4a 动态 FFI](../../plans/1398-m35-linux-ffi-scalar-provider.md) · Spark AV | T-01/02 查旧调用、准备 C/Rust 参考与失败向量，W2 可提前核 Win64 | 接 1385 采用提交再做 T-03～05。T-06 本机实跑和 x64 制备预检，T-07 交 W2 与 OS-102，T-08 标明 SysV 待验边界 | S4b 接聚合与返回边界，S4c 接回调和异步入口。未扩槽 |
| <a id="s4e"></a>[OS-100 · S4e 桌面发行候选](../../../../auto-os/docs/plans/100-m35-aunix-desktop-release-adoption.md) · Spark OS + W 发行 | W T-01 交 H1，S T-02 核 X4 的 Counter、真实 Notes 与工具 | T-03 固定 H2，T-04 产出 H3，T-05～08 核 B05、非图形切换及交接。按 r3 可独立归档 | OS-102 按 H3 核现场交 H4。D04 先预审，待 H4 后再判采用 |
| <a id="s5a"></a>[OS-101 · S5a 全产品清单](../../../../auto-os/docs/plans/101-m35-linux-product-inventory.md) · Spark OS | S T-01 冻结，T-02 在 Spark 独立复算。T-03～05 生成器不等图形窗口 | T-06 逐行核对并交 W3，T-07 交首发五款、其他批次和缺口。基线 29 入口、28 产品与 5 首发分别核 | S5b 接业务动作，S5c 接同量任务，S5d 接范围与差额 |

**新批次额外实施位建议**　以下按可用资源分派，任务编号只表示本案内顺序。

| 可用 Spark 实施位 | 建议顺序 |
|---|---|
| 1 个 | 先冻结 OS-101 的输入，同时收 OS-100 H1。优先完成 UI-277 已预约真窗，等待桌面时做 OS-101。1385 采用后排 1398，已约定的 Nix/VM 窗口优先供 OS-100 |
| 2 个 | 一位做 UI-277 → OS-100，另一位做 OS-101 → 1398。两位先交输入，等待阶段可穿插各自下一案的准备 |
| 3～4 个 | UI-277、OS-100、OS-101 各一位，1398 可先由清单负责人接续。第四位可独立做 1398 的原版探针和后续实现 |

**共用窗口**　Spark 的 X11 真窗与 Windows 侧的现场验收可跨机并行。Aunix 上的 1397 全批、OS-102 接收的 1398 GNU 专项及 OS-100 发布/回退分时。UI-277 若影响发行路径，Wayland 对照排入 W 阶段。Nix 构建机、Spark 制备机和真实执行机均需具名。

<a id="w-route"></a>

## 1.7 W1～W4 · 本期两端迁移与过渡签收

[Design 83](../83-spark-native-linux-and-arm64.md#windows-acceptance) · [来源计划登记模板](../../guides/m35-spark-execution.md#w-handoff) · [后续里程碑](v06-m4-m13-platforms.md#windows-acceptance)

M3.5-W 复用 W1、W2、W3a，M3.5-A 由 W3b 负责。各端验收均从同一组冻结提交起步。1397 与 OS-100 取得的同版结果优先复用。W4 本期保留，M4 起由每期两份计划直接交联合签收。

**执行顺序**　W4 T-01～02 先建范围表，与 W1、W2、W3a、W3b 的准备和早验并行。冻结后四案分别核差额。W4 复算并交 S5d，不反向等待。S5c/D7 可先取分项结果。W3 泛指两份独立计划，现场输入、结果、采用版本及未验项分别记录。

| 责任计划 | 立即准备 | 候选冻结后必须交付 |
|---|---|---|
| <a id="w1"></a>[W1 · Lang-1399](../../plans/1399-m35-windows-language-aac-acceptance.md) | 语言前端、语义、标准库、AV/A2R、AAC 可移植、固定组与工具。核 1394-r02、1395、已有 D0/D1 及 1396 的可复用证据 | 按组和真实消费者核覆盖，逐项给来源、预期、执行数、差额、旧版与复验。原生链交 W2 |
| <a id="w2"></a>[W2 · Lang-1400](../../plans/1400-m35-windows-native-abi-acceptance.md) | 1385、1390/91、1398、AAC 原生接口、S4b/c 等后续来源。首个 ABI 样本可提前验 | Win64 ABI、PE/COFF、DLL、缓存、恢复及错目标拒绝。Windows 只验本机，Aunix 结果另列 |
| <a id="w3"></a><a id="w3a"></a>[W3a · UI-278](../../../../auto-ui/docs/plans/278-m35-windows-ui-desktop-acceptance.md) | UI-275、UI-277、OS-100/101 及已归档的共享 UI/工具触面，后续补 S2e、S5b | Windows 组件、输入、窗口、桌面、应用清单、安装与回退。Linux 专项说明不适用依据，缺 Windows 覆盖要具名 |
| <a id="w3b"></a>[W3b · OS-102](../../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md) | 集中接 1390/91 旧 ELF、1398 SysV、1397 语言实测、UI-275/277、OS-100 H3、OS-101 及后续交付 | x64 收件、命令与 ABI 分列。真实 COSMIC 核事件、菜单、服务、升级与恢复。H4 交 D04 和 W4 |
| <a id="w4"></a>[W4 · Lang-1401](../../plans/1401-m35-windows-milestone-signoff.md) | 对主线变更、在途、归档、未登记旧案和跨仓输入独立清点，给 W1～W3 分配唯一责任 | 核每个检查的冻结身份、实际终态、复用依据、变更影响和回退。分别签 Windows 与来宾 x64 命令、ABI、GUI，交 S5d 联合签收 |

**四类处理。** 普通待验随 Git 交接。共享格式、ABI、安装与数据风险优先早验。Windows 生产任务和双端交付照原计划。已证实影响来源案承诺的回归先修复。普通待验不会阻塞 Spark 归档，缺项、未解决失败和未获证据的必验项会阻塞 W4。已归档案在 W 计划补证或关联修复，不重开。

**当前交接**　1394 的合入提交 `6f30838737` 对应 `1394-r02`，旧 r01 仅供调查。1395 以 Spark 归档为准。1396 只证明指定语法组实跑，W1 仍核原请求身份及用例差额。1397 两机制备保留。OS-100 交 H1～H3，OS-102 交 H4。

**现场排期**　两项可并行准备，共享本机键鼠时错峰。UI-278 补原生 100% 等差额。OS-102 先核 V-09 非图形与 ABI，进入 VMware 桌面后优先验 UI-275，再核 UI-277 的受影响入口。H3 到位可以独立开测真实 Notes 和 Counter 的两模式、两入口及连续回退。OS-101 逐入口核四列状态和实际执行环境，后续 S2e、S5b 同样交 W3b。来宾锁屏只卡现场项。

<a id="local-linux"></a>

## 1.8 L 路线 · Spark 本地 Linux 验证

先在 Spark 的三仓主检出核对本节与正式计划修订。2026-12-19 只读观察，Spark 的语言仓 `b724004c3`、UI 仓 `13bb8793`、OS 仓 `0d30af3` 均早于本批文档。按实际同步结果继续，在途树先保留，勿在旧检出重复取号或退回 1389 的旧状态。

| 计划 | 前置与实施 | 交付和限制 |
|---|---|---|
| <a id="l1"></a>[L1 · UI-279 Weston](../../../../auto-ui/docs/plans/279-m35-spark-nested-weston.md) | Spark 桌面。复用 UI-263/272/275，在 X11 上运行 Weston，Wayland 原生 Counter 与故意断开 socket 的反控 | 供 UI-277、S2e、S5b 和后续普通 UI 按能力取用。原 X11 及独立 RQ 要求保留 |
| <a id="l2"></a>[L2 · OS-103 ARM64 来宾](../../../../auto-os/docs/plans/103-m35-aunix-arm64-kvm-feasibility.md) | Spark 本地 KVM、发行仓独立配置、Nix 构建、来宾桌面与应用。与 L1 无上下游硬依赖 | 按层报告可用、受限或不可行。向 S5c 交成本，向 S5d 交使用建议及 x64 边界。不能签 H3/H4 |

L1 需可重复操作和复审。L2 交可复核的可行性结论，不承诺 ARM64 正式发行或图形加速。前置未获授权、缺窗口或没有实测保留待验，不伪造技术否决，也不阻塞原 x64 路线。S5d 记录结果与未覆盖项，不以成功移植为前提。

<a id="later"></a>

## 2. 后续立项顺序与开工条件

**还有 10 项待立。** 先准备下面四项的样本和设计，再按已采用的接口冻结实施合同。其余六项等实际证据确定分母。此表不分配编号。

| 立项时机 | 工作包 | 主办及依赖 |
|---|---|---|
| **可先写设计和样本** | **S2e、S3d、S4b、S4c** | S2e 先查 Notes 服务，接 S2d。S3d 先列运行时缺口，接 1391 的启动与链接约定。S4b/c 先备跨编译器、回调样本，S4a 交加载和 ABI 接口后分树推进 |
| **等实际结果再定验收量** | **S3e、D4、S5b、S5c、D7、S5d** | S3e 等 S3d。D4 接 1395 与 1391，运行时再接 S3d。S5b 等应用清单和模板，S5c 等同版工作量，D7 等 D2～D6 可比证据，S5d 最后独立汇总 |

### S 线交付条件索引

下列 13 项含本批四案和 S4d。其余 8 项与 [D4](#d4)、[D7](#d7) 构成上述 10 项。

| 阶段 | 代号与责任仓 | 交付和进入下一项的条件 |
|---|---|---|
| S2 | [S2d · UI-277](#s2d) | 接 S2b/c。Counter 两后端×两模式，样本与增量变体、双实例、失联重开 |
| S2 | S2e · Notes、OS、UI | 接 1384、S2d 和实际服务。Notes 中文编辑、失败保旧、再保存、重启与数据目录。同步输入与媒体基础项 |
| S3 | S3d · Lang | 接 S3c。字符串、集合、页分配、错误清理、调度与系统 I/O 的原生运行时，核两个架构 |
| S3 | S3e · Lang | 接 S3d、1375 语料。原生直接 AC 与 AV、A2R 的同源语言、标准库及 B10 成本对照，回交 1378 的 ARM 扩展 |
| S4 | [S4a · Lang-1398](#s4a) | 接 S1 与 1385。FFI-4A.1，目标感知的加载、标量/浮点动态调用与双向 provider |
| S4 | S4b · Lang | 接 S4a。FFI-4A.2，结构体、HFA、按值传参与返回的跨编译器对照 |
| S4 | S4c · Lang | 接 S4a 与 1373/1374 已有样本。FFI-4A.3，Linux 回调、POSIX 完成端口与迟到回收。接 S3d 后核直接 AC |
| S4 | [S4d · Lang-1397](#s4d) | 已立项。原 1377 Agent 交 Windows 基线与同版复算，Spark 制备，Aunix 实跑，接 X1 及 X0 通道，保留旧入口 |
| S4 | [S4e · OS-100](#s4e) | 接 X4 的 x86-64 GNU 候选、B05 与发行配置，核 Nix 包装前后身份、非图形切换和恢复。实际装载、交互与数据回退归 OS-102。无需等待 S2c 或 S4d。ISO 归发行仓 |
| S5 | [S5a · OS-101](#s5a) | C01 清单按仓、产品和可执行入口去重，接 S2 模板。覆盖首发和其余 Linux 应用，逐项建立责任计划与重验条件 |
| S5 | S5b · 应用仓、UI | 先验五款首发，再分批验编辑、阅读、媒体、工具和剩余应用。按真实服务、图形设备与重开归档。与 M3 的发行入选分列 |
| S5 | S5c · Lang、UI、Man | 固化 Spark 日常、受影响组、批量与独占时段，复测容量和可迁移比例，确保 Windows 专项与 x86 回归未丢 |
| S5 | S5d · Lang、UI、OS、发行仓 | 接 W4、L1 和 L2 调查范围后复核 Windows、Spark 原生、两种 x86 制备与 Aunix 目标同版记录，核失配拒绝和旧路径恢复，独立签收 M3.5 |

**计数**　S0 两项、S1 四项、S2 五项、S3 五项、S4 五项、S5 四项，共 25 项。加 X 线 5 项、D 线 8 项、W 线 5 项、L 线 2 项共 45 项。S 有 8 项、D 有 2 项待立。X4 两份计划按一个交付单元计，1397 两端协作也只计一次。

<a id="writers"></a>

## 3. 与 M3 的共同写入和切换规则

| 写入者 | 文件或边界 | 交接规则 |
|---|---|---|
| [1397 · S4d](#s4d) | `scripts/prepare_ace_linux.py`、`scripts/ace_linux_suite.py` 及原 x86-64 包格式 | 1377 已交付。Spark 统一写入宿主适配与共享脚本，Windows 以原命令核对。涉及 Native 特性先与 1385/1390 协调，传输工具 1389 已交付 |
| [1398 · S4a](#s4a) | `av-core/src/foreign_exec.rs`、`av/src/foreign_source.rs` 与标量专测 | 接 1385 目标事实，1390 继续主写 Native 注册。更新动态加载时向 1397 交最小复验集 |
| [UI-277 · S2d](#s2d) | Counter 组合检查器、实例与宿主恢复 | 不改公共 Counter 原件。与 UI-275 先交变体与后端版本。若改包或运行时，交 OS-100 复验 |
| [OS-100 · S4e](#s4e) | OS 安装态预检与真实候选，W 维护发行仓接口 | 交 H1～H3，OS-102 接续 H4。UI、Man 产品修复归各仓，D04 独立采用 |
| [OS-101 · S5a](#s5a) | OS 清单生成器、差异测试、产品报告 | 只读 `apps.manifest`、组合 pin 和两端证据，应用改动由各独立仓接手 |
| 1381 | `scripts/fixed-tests.py`、`scripts/test-groups.toml` 及工具定位 | 1377 先交旧入口兼容条件。1380 只量成本，1383/1384 先交需要的程序和样本，新增组由当前写入者一次接纳 |
| 1382 | `crates/av-core/src/platform_io.rs` 及 AV 平台测试 | 与 1385 先核 x86 目标常量的使用者。1370/1372 的 AV 调度和展开保持原分工 |
| 1385 | `crates/native/src/mn_target.rs`、`config.rs` 及缓存 | 保持旧枚举匹配兼容。后续 S3 改发射与运行时。涉及 `lower.rs` 等文件先接 A08 已落主变更 |
| 1373、1374 | 原 FFI 时钟、回调与取消 | S4a～c 复用同源行为，不要求在途 Windows 计划增做 ARM 验收 |
| 1375、1376、1378 | 1375 给公共输入与平台键，1376 签 Windows，1378 签 x86 同源对照 | 1383、1384 用已有最小样本先行。若 M3 先结束，S3e 继续补 ARM 对照，不重开归档 |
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
