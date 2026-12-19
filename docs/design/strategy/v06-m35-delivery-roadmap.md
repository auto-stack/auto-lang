# v0.6 M3.5 · Spark 与 ARM64 联合交付路线

2026-12-19 · r9 · [D 路线与首批六案](#d-route) · [按机器分派 23 案](#dispatch) · [第二批四案](#batch2) · [版本路线](../../roadmap-v0.6.md#v06-m35) · [Design 83](../83-spark-native-linux-and-arm64.md) · [执行指南](../../guides/m35-spark-execution.md) · [M3 联合排期](v06-m3-wave45.md)

**目标**　按 [Spark First](../83-spark-native-linux-and-arm64.md#spark-first) 组织开发。S0～S5 建立原生 Linux 与 ARM64 能力，[X0～X4](#cross) 交付到 x86-64 Aunix，D0～D7 迁移开发、回归和验证工作。共 **38 个交付单元**。S 首批 8、X 五案、S 第二批 4、D 首批 6，共 **23 份正式计划**（语言仓 16、UI 仓 7，含已归档），其余 15 项待细化。与 M3 的 50 项和可选范围分别统计。

<a id="first"></a>

## 1. 首批分发与交接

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
| <a id="x0"></a>X0 | [Lang-1389 三机部署通道与结果回收](../../plans/1389-m35-spark-aunix-transfer.md) | C 的开发环境已验证，Spark 可直接联调。Windows 主办正式工具，和 X1、X2 并行 | [C 操作](../../guides/m35-spark-execution.md#dev-tunnel)用于开发。正式 B 拉取、A 中转、C 工具接入、目标核验、保旧恢复、SDK 回传和结果回收按 r2 验收 |
| <a id="x1"></a>X1 | [Lang-1386 Spark 到 x86-64 的 Rust、C 和 C++ 工具链](../../plans/archive/1386-m35-spark-cross-toolchain.md) | ✅ 已归档（2026-12-19，合入 `a51d39bda`） | `scripts/aunix_cross.py` 交付（`test_aunix_cross.py` 14/14），语义指纹 `a605934d...`；Aunix 实跑 `v19` C/C++/Rust/混合（42）与 `v20` 混合（43）全绿，坏摘要执行前拒收 |
| <a id="x2"></a>X2 | [UI-264 Aunix SDK、目标库与 sysroot 版本化](../../../../auto-ui/docs/plans/archive/264-m35-aunix-sdk-sysroot.md) | ✅ 已归档（2026-12-19，合入 `auto-ui` `2e78d054`） | `scripts/aunix_sdk.py` 交付（`test_aunix_sdk.py` 14/14），Aunix OpenSSL 3.6.5 同 derivation 导入校验（`74e009a9...`，146 文件）、交叉链接与 `nix-ld` 装载（`compile_ver=runtime_ver=0x30600050`）全绿，冻结重放通过 |
| <a id="x3"></a>X3 | [UI-265 Spark 交叉构建 Counter 与 Aunix 实包验收](../../../../auto-ui/docs/plans/archive/265-m35-spark-counter-cross-package.md) | ✅ 已归档（2026-12-19，合入 `auto-ui` `c7dcdbf4`） | X1+X2 产出纯 Wayland x86-64 `original`/`inc2`（0 X11、`max_glibc=2.39`），锁审计仅新增 `a2r_biz`/`autonix-counter`；10/10 变异+真实 `zig-ld` 缺库+`verify|promote|release` 全回滚；Aunix `session 240` 只读实测 `0→1→2`/`0→2→3`、`rqhost` 首帧、`HostLost` EOF `8ms`/`7ms`（注：`ui-desktop`/无头截图/Windows 对照如实记录） |
| <a id="x4"></a>X4 | [UI-266 AutoUI、AutoMan 与 Notes 的批量交叉制备](../../../../auto-ui/docs/plans/archive/266-m35-spark-batch-cross-delivery.md) · [UI-276 Notes 整包与 ui-desktop 补完](../../../../auto-ui/docs/plans/archive/276-m35-spark-notes-a2r-package-and-os-launch.md) | ✅ 已归档（2026-12-19，`UI-266` 合入 `796a434e`；`UI-276` 补完合入 `c1eb2d36`） | `UI-266` 交 `prepare_autoui_linux.py`、`build_aunix_batch.py` 与 `ui980` 跨宿主修复（`tools-normal`/`tools-checked-av`/`service-counter`）；`UI-276` 补齐 `rust-ui` `--emitter` 回退、`--json-out`、防陈旧二进制与 Linux `rqhost` 失败关闭，整批 `ui-276-notes-r01`（`notes` `required: true`、`auto-os/apps/auto-notes` `78d2b4a`）与 `auto-os` `ui-desktop`（零改 `auto-os`）交叉构建全绿；Aunix `session 240` 纯 Wayland 实测篡改拒收、缺 `rqhost` 失败关闭、`counter`/`notes` 双模式（`notes-data/inbox.db`、首帧、`HostLost` EOF `4ms`/`7ms`）、只读零写入与零残留（注：陈旧示例 `015-notes` 45 处 codegen 错误单列债务） |

**当前接力（2026-12-19）**　Aunix 已主动建立 C。Spark 上运行 `ssh aunix 'uname -m'` 应得到 `x86_64`。实测 Spark ARM64 用 Rust + Zig 编出两个 GNU ELF，目标程序输出 42，测试 4/4 通过，坏摘要、坏输入与失败用例均有独立结果。见 [1389 §9](../../plans/1389-m35-spark-aunix-transfer.md)。本次只验证开发通道，不抵扣 B/A 及应用测试。

1. **Spark**　1386 与 UI-264 已分别通过 Aunix 探针和 SDK 真实装载验证。UI-265、UI-266 接已归档的 X1、X2，在本案目录按采纳版本重建工具和 SDK，复核指纹与来宾代际。
2. **Windows** 继续 1389 的收件合同、正式 B/A 对照与恢复。Spark 工具接 C 后沿用同一清单、结果与目标身份。C 已能用于独立开发验证，无需等统一工具合入。虚拟机完整重启后的自恢复留到可用维护窗口。
3. **X3/X4** 在 X1/X2 输入可用后，用 C 做受控包验证。真实 Wayland 会话、Counter 业务、Notes、安装恢复和正式通道分别记录。C 不自动改变发行采纳路径。

**第一轮**　1379 采机器、源码和可用工具。X0 独立做正式清单与模拟收件，在获准目标上用小样本打通 B、A 两条路径。有独立实施位时优先安排通道验证。X1 与 1381、1382、1385 并行，使用独立最小工程。X2 可同时清点 Aunix SDK。X3 先跑 Windows 参考或核有效的同版收据，X4 先查应用与服务清单。UI-263 的 X11 开发配置保持独立。额外有两个实施位时各领 X1、X2，随后转 X3、X4。若共用原生线三位，优先让 1379 的执行者交基线后用小样本核 X0，再负责 X1，1381 的执行者交最小入口后负责 X2，1382 继续推进。1380 单独排期。若 X1、X2 只有一个实施位，先交 X1 混合产物，再接 X2 的目标库。1380 的独占计量与交叉构建错开。

**第二轮**　X0 交已验路径、目标绑定、失败恢复和结果回收。X2 可复用反向交付，X1、X2 的本机构建均可先行。X1 交可执行工具选择，X2 交首份通过校验的 SDK。并行验证 X3 的发射器和 X4 的 UI/Man 工具。1383 已交的最小 A2R 能力可复用，实际前置是受检工程能在 Spark 生成 Rust。若依赖闭包在 AV 或 ACE 构建失败，按首错交 1381/1382/1383，独立的 SDK 和 Rust 交叉样本继续。若 Notes 仍缺 B07/C03 服务或入口，优先完成其他工具，保留 Notes 待验。

**第三轮**　X3、X4 的开发联调可先走 C。正式跨机验收优先用 B，明确记录改用 A 的原因和收据。用 A 交包不能关闭 B 的实测。按目标和窗口依次验基础探针、Counter、工具包和 Notes。可复用相同输入与产物的已签收证据。X3 交单包核验入口，X4 运行整批恢复对照。无需等 ARM64 原生 AC 完整交付。X4 不负责镜像制作或直接替换正式发行默认值。S4d、S4e 互不等待，分别在各自目标通过后切换。

**合并顺序**　X0 可独立合入，不给 1377、1378 加前置。X1 与 X2 各自先交版本化输入格式和测试，再合 X3 的打包适配，最后合 X4 的批量入口。先交阶段成果可以并行验证。下游按正式采用提交重核版本、锁、工具和 SDK 摘要，跨仓分支上的结果不能直接冒充正式验收。

<a id="dispatch"></a>

## 1.2 按机器分派 23 份正式计划

**主开发机** 指运行实施 Agent、持有该案实施树并完成主要调试的机器。Windows 主办 3 案（1385、1389、1396），Spark 主办 20 案（含已归档的 Lang-1379～1384、1386 和 UI-263、264、272）。下表保留历史开工顺序，当前接力见[第二批](#batch2)与 [D 线](#d-route)。D 的轮次与 S/X 单独计算。Aunix 负责提供 SDK 来源与 x86-64 目标验收。每案只有一份可编辑实现，其他机器核同一修订。进度和归档统一回到各仓主检出。表中轮次表示最早可以集中推进的工作，同轮可并行，前置产物一到就能接手，无需等整轮合并。

| 轮次 | 计划与交付 | 主开发机 | 最早可做，进入实测的依赖 | 跨机验证与并行边界 |
|---|---|---|---|---|
| 1 | [Lang-1379 · S0a](#s0a) 机器和构建基线 | Spark | 第一时间核 CPU、工具、源码和最小构建 | 先交机器身份，再交可重复命令。其余各案可同时做静态调查 |
| 1 | [Lang-1389 · X0](#x0) 三机部署 | Windows 主办工具，Spark 发起 C | C 已完成独立样本。继续做正式收件、结果校验与恢复 | Aunix 维持 C，Spark 可自主测。B 由来宾拉取，A 由 Windows 备用中转 |
| 1 | [Lang-1385 · S3a](#s3a) AC 目标、ABI 与缓存 | Windows | 先查目标模型，和 1382 约定常量边界。共享降层文件按 A08 写入顺序接手 | Windows 验 PE 与固定组，Spark 核 ARM 宿主，Aunix 复验受影响的 x86 ELF |
| 1 | [UI-264 · X2](#x2) Aunix SDK | Spark | 先从 Aunix 核同代头库、做离线导入。实机接 1379，链接接 X1 | 可与 X0/X1 并行。X0 可反向送件。Aunix 验装载，交 UI-266 共享脚本 |
| 2 | [Lang-1381 · S1a](#s1a) 原生工具与测试组 | Spark | 接 1379 最小构建，先核 1377 旧入口边界 | 与 1382 并行，先交可运行小组给 1380，再接 AV 用例 |
| 2 | [Lang-1382 · S1b](#s1b) AV 平台 I/O | Spark | 接 1379，复验已有 ARM 实现，和 1385 对齐 x86 常量 | 1381 接固定组。Windows 核 Win64，Aunix 复核 x86，二者可按采用版本复用证据 |
| 2 | [Lang-1386 · X1](#x1) Rust、C、C++ 交叉工具链 | Spark | 接 1379 工具身份，独立工程先行 | 与 1381、1382、UI-263 并行。先给 X2 目标工具，再在 Aunix 执行混合样本 |
| 2 | [UI-263 · S2a](#s2a) X11 与纯 Wayland 配置 | Spark | 已归档，沿用已验的开发特性与发行边界 | Spark 验 X11 真窗口，Aunix 验纯 Wayland。协调 UI-261 的 Cargo 和锁文件 |
| 2 · 独占 | [Lang-1380 · S0b](#s0b) 构建和测试成本 | Spark | 1379 交首条稳定命令即可量构建，完整小组接 1381 | 单排低负载时段。避开大编译、批量回归、模型负载和图形计量，不阻塞 1381 |
| 2 · 并行 | [UI-272 · S2b](#s2b) 受检 AV 两种窗口 | Spark | 接 1383 和 UI-263 的开发配置，先做无头和参数控制 | 实机 X11 独占，先交 UI-271 独立 RQHost。Windows 复核受影响的 CLI |
| 2 · 并行 | [UI-271 · S2c](#s2c) ARM64 A2R 开发包 | Spark | 已归档，复用 ARM64 整包与启动入口 | RQ 接 UI-272 宿主。Windows 制备原 x86 对照，Aunix 验 B05 不误收 |
| 2 · 并行 | [Lang-1390 · S3b](#s3b) AArch64 对象 | Spark | 先核 ISA，正式接 Windows 的 1385 | 交 1391 可重建对象与符号。Windows 验 PE/缓存，Aunix 验原 x86 |
| 3 | [Lang-1383 · S1c](#s1c) AV 与 A2R 同源执行 | Spark | 接 1381 工具和 1382 最小平台能力。1375/1377 清单晚到则补差 | 先交受检执行与发射能力，支持 1384 和 UI-265。无需直接 AC ARM64 完工 |
| 3 | [UI-265 · X3](#x3) Counter 真包 | Spark | 先核 Windows 对照。实包接 X1、X2 和可在 Spark 运行的受检发射器 | 可与 1383 后续验证并行。交付接 X0 已验通道，Aunix 验两种窗口及变体，发行配置与 UI-263 对齐 |
| 3 · 接力 | [Lang-1391 · S3c](#s3c) 启动与可执行 ELF | Spark | 先核链接器，发射接 1390 和 1382 | Spark 实跑直接 AC。可与两案 UI 窗口开发并行，旧目标分机复核 |
| 4 | [Lang-1384 · S1d](#s1d) 原生标准库与回环 | Spark | 接 1382 平台能力和 1383 最小执行路径 | 和 UI-266 并行，交真实文件、网络与错误恢复结果。x86 验收仍由 1377 负责 |
| 4 | [UI-266 · X4](#x4) 工具与应用批量交付 | Spark | 工具可在 X1、X2 和共享脚本交接后先做。整批接 X3 与真实 Notes 的 B07/C03 | Windows 留同版对照，X0 交包，Aunix 验 AutoUI、AutoMan、ui980、Counter、Notes 与整批恢复 |
| D 首轮 | [Lang-1392 · D0](#d0) 分工与交接 | Spark | 已归档，复用指南 §8 交接规约 | Windows 核回签字段和例外，D6 消费 |
| D 首轮 | [Lang-1393 · D1](#d1) 测试组盘点 | Spark | 已归档，复用 D1 分组审计 | Windows 核专属组，先交 D2/D3/D6 的子集 |
| D 第二轮 | [Lang-1394 · D2](#d2) 通用语言试点 | Spark | D1 交试点清单，D0 交身份格式 | Windows 验共享消费者，Aunix 保留原 x86 验收 |
| D 第二轮 | [Lang-1395 · D3](#d3) AAC 通用开发 | Spark | D1 交 AAC 清单，D0 交身份格式 | Windows 核 native/PE 边界，D4 接未迁项 |
| D 第二轮 | [Lang-1396 · D6](#d6) Windows 定向回归 | Windows | 已归档 | Spark 已核回执，首版仅开放获准的 `ace-syntax` |
| D 图形 | [UI-275 · D5](#d5) 普通 UI 组件 | Spark | 先做业务与无头基线，真机按 UI-263/272/271 接入 | Windows 同源组件核验，Aunix 验 Wayland 目标 |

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

**建议分派**　Windows 优先交 1385 的目标合同，1389 独立推进。Spark 可先做 1390 的准备。1385 到位后按 1390 → 1391 推进。UI-275 和 S2d 按各自范围复用 UI-271、UI-272 的已验入口。

<a id="d-route"></a>

## 1.4 D 路线 · 开发环境迁移

**主办与依赖。** D0～D7 属 M3.5。在交接中写 `M3.5-D6` 或正式计划号，避免与 M3 的 D06 发行工作混淆。下表描述分工，现有 S/X、1377、1385、1389 和在途 UI 计划保持原主办机与验收。D0～D3 与 D6 已归档，Windows 对照以各案回签状态为准。执行前复核主检出的最新版和[操作指南](../../guides/m35-spark-execution.md#d-work)。

**交 M4～M13。** D0/D1 交可核对的样本和未覆盖组，D2/D5 交 M4 语言与 UI 入口，D3/D4 交 M6/M7 的 AAC 缺口及宿主证据，D6/D7 交各阶段回签和回退依据。S3/S4、X 线按[能力与采用条件](v06-m4-m13-platforms.md#entry)分别交 ARM64 原生、Windows AMD64 兼容对照和 Linux AMD64 目标证据。后续接力不增加 M3.5 的交付单元，不改变在途主机。

| 路线与计划 | 主办 | 接手条件 | 交付与独立验证 |
|---|---|---|---|
| <a id="d0"></a>[D0 · 1392 开发分工与交接](../../plans/archive/1392-m35-spark-first-development-handoff.md) | Spark | ✅ 已归档（2026-12-19，合入 `e35490e2e`） | 冻结指南 §8.1～§8.3（12 列五场景表、`m35-input-manifest/1`、`m35-win-request/1`、`m35-win-result/1`、跨 OS `inputs_sha256` 与 `test_set_sha256` 公式）；Spark 与 Windows 同版 `4998286250` 实跑 `ace-syntax` 均 `175/175 PASS`（`inputs_sha256=224796c5...`、`test_set_sha256=80f47e7b...`、`D1 ingest_receipts` 验收通过，39/39 + 25/25 反控全过） |
| <a id="d1"></a>[D1 · 1393 固定组平台审计](../../plans/archive/1393-m35-fixed-group-platform-audit.md) | Spark | ✅ 已归档（2026-12-19，合入 `f4dd1600c`） | `scripts/m35_group_audit.py`（只读审计/diff/回执校验）+ `test_m35_group_audit.py` 7/7；173 组全分母（`candidate_runnable` 43、`mixed_split_required` 105、`platform_exclusive` 15、`unknown` 10），交 D2/D3/D6 切片；Spark 实跑 `ace-syntax` 175/175、`ace-spark-av` 4/4；同版 Windows `ace-syntax` 回执待 Windows D0/D6 回签 |
| <a id="d2"></a>[D2 · 1394 语言开发试点](../../plans/archive/1394-m35-language-spark-development.md) | Spark | ✅ 已归档（2026-12-19，合入 `6f3083873`） | `ace-syntax` 180/180、`ace-semantics` 307/307（解锁 53 项可移植测试，余 1 条过滤前历史 `cfg(windows)` 项）、`ace-lowering` 12/12、`ace-spark-av` 4/4、`ace-spark-a2r` 19/19（含 ELF64 `AArch64` 直跑与负控），报告 [plan-1394](../../reports/plan-1394.md)；同版 Windows x64 MSVC 回执待 D0/D6 回签 |
| <a id="d3"></a>[D3 · 1395 AAC 通用开发](../../plans/archive/1395-m35-aac-portable-development.md) | Spark | ✅ 已归档（2026-12-19，实现 `2284aa151`） | `ace-aac` 28、`ace-aac-frontend` 4、`ace-aac-incremental` 22 例通过，见[报告](../../reports/plan-1395.md)。Windows 同版回签待验。D4 接 Host 文件服务、Bridge 域拒绝、CTE 和 Gen1 worker 构建问题 |
| <a id="d4"></a>D4 · AAC 原生 Host 和 Bridge，待立项 | Spark | D3 和 S3c 可先核最小进程，运行时接 S3d，涉及 FFI 再接对应 S4 项 | 从 ARM64 ELF 启动、host、桥接、CTE 到真实 Gen1 最小输入，核错架构和服务拒绝。Windows 保留 PE 对照。M7 完成三代与完整认证 |
| <a id="d5"></a>[D5 · UI-275 普通组件与应用](../../../../auto-ui/docs/plans/275-m35-spark-first-ui-components.md) | Spark | 复用 UI-263 的 X11 和 UI-272 的 AV，A2R 接 UI-271 | 同源组件修改、事件、主题、重建和恢复，Windows/Wayland 各验平台差异。复用 S2 不重做宿主 |
| <a id="d6"></a>[D6 · 1396 Windows 按需回归](../../plans/archive/1396-m35-windows-targeted-regression.md) | Windows | 已归档（2026-12-19，合入 `b37c75fa41`） | [一次性入口](../../../scripts/m35_windows_regression.py) 仅接获准的 `ace-syntax`。请求与回执 v1 在 `8c61504fa5` 两端实跑 180/180，Spark 按原件复核。其他组保留 D0 手工交接，详见[报告](../../reports/plan-1396.md) |
| <a id="d7"></a>D7 · 成本复核与默认入口切换，待立项 | Spark，Windows 对照 | D2～D6 分项交数据，与 1380、S5c 共用同版结果 | 按场景核等价、资源成本、实际迁移量和回退演练，明确推荐入口、例外与复核触发。无同口径数据保留原路径 |

**执行顺序**

1. 1392 交接规约与 1393 分组审计均已归档，后续按采用版本直接复用指南 §8 与 D1 审计结果。
2. D1 先交语言与 AAC 的具名清单，1394、1395 分树并行，1396 已完成一次 Windows 定向回归及 Spark 回签。阶段交接必须钉提交和字段版本，输入变更要复核。D2/D3 不以 D6 工具交付作为开工或收尾的循环依赖。
3. UI-275 可同期做无头验证，复用已归档的 UI-263、UI-271 和 UI-272，真实窗口预约错峰，先 AV 后 A2R。依赖未交或锁屏不能记产品失败或通过。若只能再开一个 Spark 实施位，优先 1394，然后 1395，已获桌面窗口时优先完成 UI 真机段。
4. D3 给出 Host/Bridge 证据且 S3c 可启动后再细分 D4；D7 等 D2～D6 有可比较结果再立项。D4/D7 本批不取号。S3e 的后端比较、S5c 的容量调查和 D7 的采用决定分别记账。

**共享写入。** 1392 管交接和指南公共段，1393 管盘点工具与分类，1394 管通用组的试点，1395 管 AAC 夹具与试点，1396 管 Windows 本地请求入口。每案优先独立文件，`scripts/test-groups.toml` 与 `scripts/fixed-tests.py` 如确需修改，先与原负责人核窗口，1393 → 1394 → 1395 → 1396 依次合入并重取静态分母，未改共享文件者无须串行。UI-275 只写 UI 仓，避开 X3/X4 包装和 S2 运行时主写文件。

<a id="later"></a>

## 2. S 线后续 13 个工作包和最早可开工节点

| 阶段 | 代号与责任仓 | 交付和进入下一项的条件 |
|---|---|---|
| S2 | S2d · UI、OS | 接 S2b/c。Counter 两后端×两模式，样本与增量变体、双实例、失联重开 |
| S2 | S2e · Notes、OS、UI | 接 1384、S2d 和实际服务。Notes 中文编辑、失败保旧、再保存、重启与数据目录。同步输入与媒体基础项 |
| S3 | S3d · Lang | 接 S3c。字符串、集合、页分配、错误清理、调度与系统 I/O 的原生运行时，核两个架构 |
| S3 | S3e · Lang | 接 S3d、1375 语料。原生直接 AC 与 AV、A2R 的同源语言、标准库及 B10 成本对照，回交 1378 的 ARM 扩展 |
| S4 | S4a · Lang | 接 S1 与 1385。FFI-4A.1，目标感知的加载、标量/浮点动态调用与双向 provider |
| S4 | S4b · Lang | 接 S4a。FFI-4A.2，结构体、HFA、按值传参与返回的跨编译器对照 |
| S4 | S4c · Lang | 接 S4a 与 1373/1374 已有样本。FFI-4A.3，Linux 回调、POSIX 完成端口与迟到回收。接 S3d 后核直接 AC |
| S4 | S4d · Lang | 接 1377、1381 及 X1 通用工具。单独验证 musl 目标与语言所需运行时。Spark 制备 x86-64 语言包，Rust、AC、provider 同源对照，在 Aunix 实跑 |
| S4 | S4e · UI、Man、OS、发行仓 | 接 X4 的 x86-64 GNU 候选、B05 与发行配置，核 Nix 包装前后身份、实际装载、版本切换和旧路径恢复。无需等待 S2c 或 S4d。ISO 归发行仓 |
| S5 | S5a · OS 与应用仓 | C01 清单按仓、产品和可执行入口去重，接 S2 模板。覆盖首发和其余 Linux 应用，逐项建立责任计划与重验条件 |
| S5 | S5b · 应用仓、UI | 先验五款首发，再分批验编辑、阅读、媒体、工具和剩余应用。按真实服务、图形设备与重开归档。与 M3 的发行入选分列 |
| S5 | S5c · Lang、UI、Man | 固化 Spark 日常、受影响组、批量与独占时段，复测容量和可迁移比例，确保 Windows 专项与 x86 回归未丢 |
| S5 | S5d · Lang、UI、OS、发行仓 | 复核 Windows、Spark 原生、两种 x86 制备与 Aunix 目标同版记录，核失配拒绝和旧路径恢复，独立签收 M3.5 |

**计数**　S0 两项、S1 四项、S2 五项、S3 五项、S4 五项、S5 四项，共 25 项。加 X 线 5 项、D 线 8 项合计 38 项。未立项为 S 线 13 项与 D4、D7。每项只计一次。S4d/e 分别保留完整语言包与发行采用的独立验收。S2、S3、S4 可以并行。S5a 清单现在即可准备，不必等全部后端。

<a id="writers"></a>

## 3. 与 M3 的共同写入和切换规则

| 写入者 | 文件或边界 | 交接规则 |
|---|---|---|
| 1377 | `scripts/prepare_ace_linux.py`、`scripts/ace_linux_suite.py` 及原 x86-64 包格式 | 先恢复 Windows → Aunix 交付。1381 只加独立原生入口。S4d 再抽公共装配，不能两案并改脚本 |
| 1381 | `scripts/fixed-tests.py`、`scripts/test-groups.toml` 及工具定位 | 1377 先交旧入口兼容条件。1380 只量成本，1383/1384 先交需要的程序和样本，新增组由当前写入者一次接纳 |
| 1382 | `crates/av-core/src/platform_io.rs` 及 AV 平台测试 | 与 1385 先核 x86 目标常量的使用者。1370/1372 的 AV 调度和展开保持原分工 |
| 1385 | `crates/native/src/mn_target.rs`、`config.rs` 及缓存 | 保持旧枚举匹配兼容。后续 S3 改发射与运行时。涉及 `lower.rs` 等文件先接 A08 已落主变更 |
| 1373、1374 | 原 FFI 时钟、回调与取消 | S4a～c 复用同源行为，不要求在途 Windows 计划增做 ARM 验收 |
| 1375、1376、1378 | 1375 给公共输入与平台键，1376 签 Windows，1378 签 x86 同源对照 | 1383、1384 用已有最小样本先行。若 M3 先结束，S3e 继续补 ARM 对照，不重开归档 |
| S3b · Lang-1390 | AC 函数发射、目标对象准入和缓存 | 接 1385，交 1391 已冻结的对象接口和测试目标。Cargo.toml 注册按此顺序 |
| S3c · Lang-1391 | 启动对象、console shim、ELF 链接、审计与执行 | 1390 交公共 emit 接口后接线。保留 1377 的 x86 入口，不改 AV 号表 |
| S2b · UI-272 | 受检 AV 入口、窗口和独立 RQHost 验证 | 接 UI-263 的开发特性，与 UI-261 协调输入文件。UI-271 只消费宿主 |
| S2c · UI-271 | 整包目标、图像校验、开发启动入口 | 和 UI-265 先约定 Rust API 写入顺序，X3 持有原交叉脚本。Man、OS 的产品改动交责任仓 |
| X0 · Lang-1389 | 拟增 `scripts/aunix_transfer.py` 与传输专测，负责开发 C、正式 B/A、目标核验、恢复与回收 | 复用现有用户服务与别名，工具不改网络、密钥或账户。X1 管工具链，X2 管 SDK，X3/X4 管包。1377、1378 保留原路径 |
| X1 · Lang-1386 | 通用 Rust/Zig 目标工具与混合探针 | 独立工具模块。1381 维护固定测试组，1377 保留旧语言包脚本。X1 不改两者入口 |
| X2 · UI-264 | SDK 来源、重建与校验，`prepare_autoui_linux.py` 中的 SDK 取用 | 先交独立 SDK 模块，再交该脚本写入权给 X4。X3 仅调用 SDK 接口 |
| X3 · UI-265 | `build_aunix_a2r_package.py`、单包生成与发布 | 主写单包，复用 X1 包装与 X2 库，不改 UI-263 桌面特性。S2c 接后再扩 ARM64 开发包 |
| X4 · UI-266 | 工具层 `prepare_autoui_linux.py`、批量入口及回退 | X2 释放共享脚本前只做独立编排与测试。AutoMan、OS、Notes 代码由各仓处理 |
| UI-263 | Iced 特性、开发与发行构建配置、后端身份 | UI-261 保留原 Wayland 业务验收。若同改 Cargo.toml 或锁，先同步已采用修订再提交。UI-263 不改发行安装策略 |

<a id="handoff"></a>

## 4. 分段采用

- **可以迁走编译和日常测试**　按 1379、1380、1381 的实际成功范围逐组合迁移。S1 的 AV/A2R 和库测试通过后，新增改动优先在 Spark 重放 Linux 业务，Windows 继续验 Windows。
- **可以迁走应用开发**　对应 S2 场景和后端通过后，应用仓默认在 Spark 开发该路径。每次增加真实包、切换图形入口、ABI、公共服务或安装清单，都在 Aunix 追加一次针对性冒烟。D04、D06、J02 保留原安装和恢复要求。
- **可以交给指定虚拟机**　X0 复核 C 的受限接入、真实正反控与断线恢复，正式路径在同一候选上实测 B、A，记录各自的真实收件、错误拒绝、恢复与回收。X3、X4 另核实际产品。仅有文件到达不能登记为应用通过。
- **可以迁走 x86 大构建**　X3、X4 通过的候选可先在 Spark 生产。正式语言包由 S4d、正式桌面包由 S4e 各自拿到 Aunix 实跑与恢复结果后再切默认制备宿主。资源超限、结果不一致或缺工具时恢复已验 Windows 路径并记录原因，禁止改包中声明来复用产物。
- **可以切换开发入口**　D7 按职责验已迁组、Windows 回签、业务覆盖、迁移成本与回退能力。Spark 优先分派不变，缺原生能力或尚无可比数据的职责保留原验证机，记录解除条件。

- **可以签收**　按设计 §6 核完整语料、平台差异、重建与恢复、应用清单和所有必做项。已获准的范围外项目逐项有来源。未执行、条件跳过和未移植保留原义。交 M4～M8 与 v0.6 总验收，ROS2 实板独立。
