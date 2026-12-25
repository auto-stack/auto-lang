# v0.6 联合 M3 · ACE 语言稳定化与 Aunix 第一代发行

2026-12-24 · r16 · [联合签收与交接](v06-m3-m35-execution.md) · W1、[W2](v06-m3-wave2.md) 全部归档，[W3 语言八项](v06-m3-wave3-language.md)已交付，现场记录与候选冻结见下表。[W4/W5 联合排期](v06-m3-wave45.md)的 1370～1378 已归档。[W6](#wave-6) 的 J01、J02、J03 全部归档（M3 50/50 已归档；J03 [1419](../../plans/archive/1419-m3-joint-milestone-signoff.md) 有条件联签，与 M3.5 共用 `v0.6-M3.5` 标签，正式 `v0.6` 未发）。承接[版本路线](../../roadmap-v0.6.md#v06-m3)与 [Design 78 §7](../78-v06-aace-and-product-architecture.md#m3-aunix)。本页维护联合 M3 分工与依赖，具体执行状态以各仓正式 Plan 为准。

**交付目标**　用户从空白测试盘安装 Aunix，拔掉安装介质后能登录、输入中文、打开应用、保存数据、更新并回退。开发者用 AV 调试同一份 Auto 源，用户安装用 ACE A2R 预编译的应用。AC Native 先做同源对照。语言团队交出 AV、直接 AC、A2R 的实测能力矩阵，以及 M4～M7 可沿用的用例与差距表。

## 1. 排期与计数

**6 个 Wave，主线 50 项，本期不增选配。** W2 把 A04、A05 细分为五份计划，W3 把 A06、A07 细分为八份计划。W4 的 A08 拆为五项，W5 的 A09 拆为三项，B10 仍为一项。首发范围按 [OS-098](../../../../auto-os/docs/specs/release/m3-release-app-scope.md) 冻结为 Notes、Explorer、AutoTerm、Launcher、Settings，Counter 独立作为平台样本。代号仅标识本路线内的分工，跨仓计划归主责仓，协作仓核本仓改动与验收。

| Wave | 建议计划数 | 核心交付 | 决定下一步的实测结果 |
|---|---:|---|---|
| [W1](#wave-1) | 6 | 语言、自举、应用、宿主和安装基线 | 有实际分母、启动路径和可重建的目标机 |
| [W2](#wave-2) | 11 | [三端首批修复](v06-m3-wave2.md)，Linux 编译、宿主、安装与恢复 | 在目标机能区别 AV 与真实 A2R，RQ 可以独立联通 |
| [W3](#wave-3) | 13 | [语言组合与标准库、首批应用与首份集成镜像](v06-m3-wave3.md) | A06/A07 按适用后端交付，Counter 和 Notes 各两种窗口模式，开发、发行分别有证据 |
| [W4](#wave-4) | 12 | 异步、错误、FFI、四款系统应用与软件管理 | 取消、错误、迟到与回收有实证。可从启动器打开文件、进入终端、改设置和管理软件 |
| [W5](#wave-5) | 5 | 语义差异收口、Native 对照、发行候选 | 必做项有明确结果，包、服务和系统可以一起冻结 |
| [W6](#wave-6) | 3 | 语言、安装、跨仓同版联验 | 候选已落主，独立复审通过，M4 可接件 |

- 纵向核算为 A 语言 24、B 平台 10、C 应用 7、D 发行 6、J 联验 3。W1、W2 共 17 项，W3～W6 共 33 项。B10 在 auto-lang 立项，计入 B 一次。选配 C08～C10 与尚待裁定的修复候选另计。
- 计划数是排期估算。跨仓独立写入若需要分别立项，在父行下挂接实际编号并更新总数。新发现的产品缺陷由原仓按根因拆修，不能为了固定计划总数合并无关改动。首发清单有变化时同步更新 C、D、J 的分母。
- **开工条件**　各波次按实际授权与依赖推进。核对主线采用提交及 Q1 最终结论，分别记录正确性、热测耗时和准备时间。普通 ACE 四组热测目标 300 秒，日常 60 秒。[Q1 收尾](../../reports/q1-tests.md)记录 ACE 热测 756.815 秒，超出目标 456.815 秒，不阻塞 M3。既有独立计划保持原授权与状态。
- **并行规则**　按表内依赖启动。可在上游交付明确的阶段结果后先做不冲突的工作，无需整波等待。公共语料、宿主入口、清单与镜像配置各指定一位写入者。候选跨仓采用前核对提交与依赖锁，输入变化时重验受影响项。验收有先后依赖的任务不可用并行开发代替签收。

<a id="windows-allocation"></a>

### 主线计划与责任仓 · 2026-12-24

**50/50 主项已归档，M3 有条件联合签收。** [1419 交付报告 §1、§2、§8](../../reports/plan-1419.md) 记录 13 仓身份、`d06-r05` 与语言实测版本差额，以及原首败、未验与受阻清单。保持本次签收范围和既有回退版本，不重冻 D06。联合标签及各仓提交见[收尾清单](v06-m3-m35-execution.md#joint-tag)。

[UI-261 · B06](../../../../auto-ui/docs/plans/archive/261-m3-desktop-input-and-file-services.md) 已归档 7/7。[Man-007 · D05](../../../../auto-man/docs/plans/archived/007-install-app-and-featurepack.md) 与独立 WinGet 支撑案均已归档。Windows 已核对 [Config-020](../../../../auto-os-config/docs/plans/archive/020-fresh-user-config-defaults.md) 的复审及 OS-109 安装重验，支撑案已于 2026-12-24 归档。保留主题回读、系统信息和其余 OS-109 转交项的原判。

**M3.5 已接收。** Spark 由 [1445](../../plans/archive/1445-m35-spark-explorer-aac-term-repairs.md) 集中处理 1419 观察到的 AAC 身份差异及 Explorer、AutoTerm 产品问题，[OS-112](../../../../auto-os/docs/plans/archive/112-m35-spark-arm64-joint-revalidation.md) 接 ARM64 两种目标。Win 已在 [1420](../../plans/archive/1420-m35-joint-milestone-signoff.md) 核 x86-64 影响和里程碑批量回归。AAC 44/44 已通过，1419 的 34/35 批次和 AV 单轮失败保留原记录。三案仅计入 M3.5，见[签收与遗留债务](v06-m3-m35-execution.md#sequence)。后续 [OS-113 实施与复验](v06-m3-m35-execution.md#spark)维持 OS-112 的 Explorer 冻结版。

| 波次 | 主项 | 责任仓 | 已交来源或后续接收范围 |
|---|---|---|---|
| [W3](#wave-3) | B07 · [Man-009](../../../../auto-man/docs/plans/archived/009-m3-public-av-a2r-rq.md) · 已归档 | auto-man、auto-ui、auto-os | 从公开命令进入 AV 与 A2R 的独立窗和 RQHost，确认事件执行者、失联恢复，Windows 回归交 UI-278 |
| W3 | D04 · [OS-106](../../../../auto-os/docs/plans/archive/106-m3-first-integrated-image.md) · 已归档 | auto-os-distro | 首份集成镜像、空盘安装和菜单入口。采用 Spark 桌面候选时核 OS-102 的 H4 |
| W3 | C02 · [OS-107](../../../../auto-os/docs/plans/archive/107-m3-counter-installed-matrix.md) · 已归档 | auto-os | 安装机八格，含 Counter 计数与 Notes 业务、实例隔离和重开回收 |
| W3 | C03 · [Notes-010](../../../../auto-notes/docs/plans/archived/010-m3-notes-installed-recovery.md) · 已归档 | auto-notes、auto-os | Notes 本机四格实测，含中文、搜索、保存失败与恢复、资源服务退出 |
| [W4](#wave-4) | B08 · ✅ 已归档（Spark ARM64） · [Term-030](../../../../auto-term/docs/plans/archived/030-m3-shared-linux-pty.md) | auto-term、auto-os-config、auto-ui | 共用 `libautoterm_core.so`（无 `libautoterm_engine.so`）、Linux 加载与符号校验、前台进程组回收与双消费者实测已交；Aunix x86-64（V-04）与 Windows 4 例原生回归待目标机回验 |
| W4 | B09 · 已归档（Spark） · [UI-286](../../../../auto-ui/docs/plans/archive/286-m3-graphics-media-devices.md) | auto-ui | 目标机渲染、媒体、缩放、设备缺失及关闭回收，分列软件渲染 |
| W4 | C04 · [Explorer-009](../../../../auto-explorer/docs/plans/archive/009-m3-explorer-a2r-file-flows.md) · 已归档 | auto-explorer | 本机中文路径与文件操作，核权限拒绝、冲突取消和重开 |
| W4 | C05 · [Term-031](../../../../auto-term/docs/plans/archived/031-m3-terminal-installed-shell.md) · 已归档 | auto-term | 从指定目录打开真实 shell，核输入、中断、退出与重开 |
| W4 | C06 · [Launcher-005](../../../../auto-launcher/docs/plans/archive/005-m3-launcher-activation-and-refresh.md) · 已归档 | auto-launcher | 以隔离根真实清单搜索、启动、聚焦并在卸载后刷新 |
| W4 | C07 · [Config-018](../../../../auto-os-config/docs/plans/archive/018-m3-settings-persistence-and-pty.md) · 已归档 | auto-os-config | 用户配置写入、应用、持久化和非法值或中断后的恢复 |
| [W5](#wave-5) | D06 · [OS-108](../../../../auto-os/docs/plans/archive/108-m3-release-candidate-freeze.md) · 已归档 9/9 | auto-os-distro、auto-os | 冻结 ISO、软件包、锁和两代恢复清单，交 J01 和 J02 并行验收 |
| [W6](#wave-6) | J02 · [OS-109](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) · 已归档 6/6 | auto-os-distro、auto-os | 安装、脱离介质启动、更新、回滚及用户数据复核，向 J03 交正式同版结论 |

首发维持五款。非首发 89 行按用户裁定留到 [M8 完成后](v06-m3-m35-execution.md#after-m8)，C08～C10 本轮不入选。M3.5 的[首轮五份补案](v06-m35-delivery-roadmap.md#s5b)已归档。后续采用新版按影响另核，不追改本次 M3 签收。

### 历史启动顺序与阶段交接

| 先启动 | 第一份可交接结果 | 接着推进 |
|---|---|---|
| A01、A02、A03 | 同版语料身份与已判定的移动、借用规则 | A04 与 A05 分开负责公共用例和 A2R 实现。A06、A07 分别补组合与工程，A08 接入异步和外部调用，A09 统一复验 |
| B01、C01 | 受检执行路径、窗口承诺与包身份 | B02、B03、B04 可按不同模块并行。B05 接第一份实包，B07 联调。B06 处理真实输入 |
| D01 | 已安装的测试系统与软件目录 | D02 与 D03 分别验证系统和用户安装。D04 接 B07，向 OS-107 提供两款同版安装件 |

**最需要尽早验证的是 B01 → B03 → B05 → B07 → D04 → OS-107 八格。** 若首个 A2R 包离开开发目录后无法启动，先解决生成、装载或资源依赖，再投入批量应用迁移。A 线和独立的安装恢复验证可以继续。

## 2. 先统一验收口径

### 2.1 谁在执行应用

| 要确认的结论 | 必须观察到什么 | 容易误判的情况 |
|---|---|---|
| AV 开发能用 | 受检源码、AV 会话、事件执行、状态变化、编辑后再运行 | 只显示第一帧 |
| A2R 实包能用 | 受检 Auto 输入、Rust 发射与构建身份、目标产物摘要、该产物执行的业务事件和可见结果 | 有 Rust 窗口或 ELF 就算 A2R |
| AC 同源可比 | 相同源码和预期、实际直接 AC 机器码与输出，注明控制台或 GUI | 拿 Gen1、A2R 或语言 ELF 替代桌面 AC |
| RQHost 可用 | 明确宿主种类、端点和会话，输入到正确实例，退出后端点、映射和子进程回收 | 用独立窗或独立 RQ 证明桌面嵌载 |
| 可安装发行 | 普通账户、只读包目录、无工程源码及 Rust 构建工具仍可启动、保存和重开 | 开发目录启动或首次运行时现编 |

M3 的发行目标仍为 x86-64、NixOS、COSMIC/Wayland。[M3.5](v06-m35-delivery-roadmap.md) 并行推进 Spark/Ubuntu ARM64 原生开发。原 Windows 交叉制备保留，Spark → x86-64 按 S4d/e 验收后才可接替对应路径。目标实跑仍在 Aunix。发行镜像沿发行仓的 Nix 构建流程。分开标注普通语言静态 ELF 和桌面环境的实际动态库、加载器及 ABI。Windows 常规回归不跑 Linux/WSL，不用 WSL 充当 Linux 验收环境。

**M3 过渡。** 普通增量在 Spark 完成，本期 Windows 与 Aunix x64 两份检查表由 J01 语言与 J02 安装等既有责任人分平台汇入 J03，避免重复立项或重开已归档计划。保留 UI-261 的真实输入、UI-263 的开发双后端与发行纯 Wayland、D04、C02/C03、D06 与 J02 的安装和代际检查。平台首次集成可早验，其他项目集中在同版候选。共同样本交[执行指南](../../guides/m35-spark-execution.md#w-handoff)。M3.5 的 Weston 和 ARM64 来宾不能代签 M3 x64。全部 Linux 应用另列，首发分母不变。

### 2.2 为什么先做两款应用

[受检桌面桥](../../../../auto-ui/crates/auto-ui-runtime/src/ui/ace_node_desktop.rs)在非 Windows 拒绝显式 AC/A2R guest；[AutoMan 入口](../../../../auto-man/crates/auto/src/cmd_run.rs)拒绝受检 `-r av/rs` 与 `-q` 组合。[生成式 Rust 窗口](../../../../auto-ui/crates/auto-ui-tools/src/rust_ui.rs)有独立窗和 RQ 模式，[UI-181](../../../../auto-ui/docs/plans/archive/181-notes-native-frontend-codegen.md)留有 Linux 生成和编译记录。这些分别证明不同能力。B01 首先走查实际执行链，B07 才验组合，C02/C03 负责产品结论。

首批四格以**独立窗和独立 RQHost**为已定范围，按[两类 RQHost 合同](../../../../auto-os/docs/specs/shell/rqhost-assembly-and-fidelity.md)分开取证。若批准的清单要求桌面嵌载，再另验其 broker、附着、焦点和关窗，不能把原来的四格改名替代。每格分别记录 AV 开发和 A2R 安装态，合计 **8 条执行记录**，每条还要核对实际服务装配方式。

| 业务 | 独立窗 | RQHost | 失败及恢复 |
|---|---|---|---|
| Counter | 键鼠驱动计数和重开 | 计数相同，双实例分离，焦点正确 | 关窗清退，宿主重启后新实例不收旧事件 |
| Notes | 中文组合输入、保存、搜索、重开 | 复用同一业务，检查候选窗和焦点切换 | 写失败保旧数据，恢复后再保存，进程重启能读回 |

### 2.3 发行仓与产品仓

发行仓 [ROADMAP](https://github.com/auto-stack/auto-os-distro/blob/main/ROADMAP.md) 的本地 M1/M2 负责 NixOS + COSMIC、安装恢复及应用接入。本次 D06 以 `D:/autostack/auto-os-distro@936e5b7b3d` 为准，见 [1419 §3](../../reports/plan-1419.md)。联合 M3 复用其 `docs/verification/M1-CHECKLIST.md` 的验收项，不替发行仓签发本地标签。发行仓自己的 M3（会话替换和 Auto→Nix）另排。[OS-062 r3](../../../../auto-os/docs/plans/archive/062-linux-native-rqhost-admission.md)只签 Windows，旧 Linux 修复副本须核对实际采用版本。[OS-097](../../../../auto-os/docs/reports/plan-097-delivery.md)的 Live 记录不能证明目标系统已安装。

## 3. 各 Wave 的实施计划

<a id="wave-1"></a>

### W1 · 六项基线，先确定要交付的东西

| 代号 | 主责与计划 | 依赖及工作 | 交付与验收 |
|---|---|---|---|
| A01 | auto-lang · [1352 语言特性矩阵（已归档）](../../plans/archive/1352-m3-language-feature-matrix.md) | **已完成**（`3bf500cf35`）：交付 [language-feature-matrix.md](../../specs/auto-test-case/language-feature-matrix.md)（16 域、46 文件 / 737 Case / 2784 行）；同一提交实跑 AV 646/649 PASS（1 FAIL `1346.length-prefix-stays-rejected`、2 ERROR `py.*` 超时）、AC 550/551 PASS（1 FAIL 同前 + 115 SKIP）、A2R 563/565 PASS（2 FAIL：`1346.length-prefix-stays-rejected`、`1090.owned-capture` `E0382`），V-05 对账与 4 负控全过 | AV / 直接 AC / A2R 分开发现与实跑完毕；已区分缺例（20 `lang.*`、3 缺 `ac-direct`、`[N]T`、`1346.length-prefix-stays-rejected`）、未执行（67 Python + 68 遗留）、已批准差异（`1262` 等）与缺陷，冻结 `language.suite.ad`（`40a0fa58...`）交 `A02` 及 `A04`～`A09` |
| A02 | auto-lang · [1353 AAC 语料复核（已归档）](../../plans/archive/1353-m3-aac-corpus-reconciliation.md) | **已完成**（纯只读取证，冻结 `suite_sha256=40a0fa58...` 同 A01）：重放 `bfda36bfd7`（715/624 必验）与当前（737/648 必验），Gen1 单代实测 **`510 PASS / 18 FAIL / 120 named_gap / 89 excluded / 0 adapter_error`**（431.00s），1143 六类 116 项全守恒、`case-aac-gen1-language-parity` **29/29 PASS**（`ace-aac-gen1` 31/33，记 `boot_native` 偏移与 `D-1142-22`） | 已追到全部非通过项、M3-A `1346`/`1347` 缺口与 `prepare-gen1`/`aac-bridge`/`foreign_source` 服务依赖表；交 `M4`～`M7`、`A05`/`A09` |
| A03 | auto-lang · [1338 内存安全（已归档）](../../plans/archive/1338-ace-memory-safety-acceptance.md) | **已完成（`dc33d2b51bd6` · Windows x64，Linux/WSL 排除）**：交付 AV `v01`–`v07`（7/7）、AC `v01`–`v06`（6/6）、`hosted.rs` 7/7、`ace-perf` V-08 2/2（10 批 AV 1,450 allocs；AC 970 events/峰值 4、1,000 轮 1,303B 零残留及观察日志上限拒）、7 项定向全绿（`sched_m2_1067` 30/30 等）与 8/9 固定组全绿（`ace-av` 2 项并行超时负载在隔离重放通过） | P0/P1 验收已沉淀 `SD-01`–`SD-03`、[auto-memory-roadmap.md](auto-memory-roadmap.md)、[04-memory-ownership.md](../04-memory-ownership.md)，D-962-C4、`sched_m2_1067.rs` 注释与运行时告警对账闭合；A2R 另交 A05 |
| B01 | auto-ui 联合 Man、OS · [UI-249 Linux 入口与打包决策](../../../../auto-ui/docs/plans/archive/249-m3-linux-entry-and-app-packaging-decision.md) | **已完成（archived `4182ae25`，规范 [linux-entry-and-packaging-decision.md](../../../../auto-ui/docs/specs/runtime/linux-entry-and-packaging-decision.md)）**：以 Counter 核对全链路、锁定 M3 发行采用预编译整包 ELF64（`x86_64-unknown-linux-gnu.2.42`）+ 独立窗 / 独立 RQHost（`$XDG_RUNTIME_DIR/autoos-rq`）与 B02～B05 单写入者合同；direct AC 边界交 B10 | 给出可重现的首个成功或具体阻断、选定的生产路径、负例及所需运行库。记录 AC 当前最远可达边界。决定 B02～B05 的接口和写入人 |
| C01 | auto-os · [OS-098 冻结首发范围](../../../../auto-os/docs/plans/archive/098-m3-release-scope-freeze.md) | **已完成（archived `8a7cb8c`，规范 [m3-release-app-scope.md](../../../../auto-os/docs/specs/release/m3-release-app-scope.md)）**：核全量 29 manifest 条目（去重 28 产品）、只读子模块 gate 与各 `pac.at`；锁定分母：Counter（平台样本 1）+ 首发必做 5 应用（Notes、Explorer、AutoTerm、Launcher、Settings）+ 选配 C08～C10 + D01 COSMIC 留用软件 | 每个应用有首发、候选或留用原软件的结论，列数据兼容、动作、失败预期和责任仓。Counter 是平台样本，单列于发行应用数之外 |
| D01 | auto-os 与发行仓 · ✅ 已归档 · [OS-088 r3（已归档）](../../../../auto-os/docs/plans/archive/088-autonix-software-baseline.md) | **已完成**（`auto-os-distro` `47481ad03e` / 合入 `20de5c4`，ISO SHA-256 `629564db20`，`AUNIX_26_05_X86_64`）：交付 50 项单源软件目录、只读 `autonix-software` CLI、GStreamer 系统插件路径与 Fcitx5 `keyboard-us` + `pinyin` 默认配置；`check-config.sh`、`nix flake check`、`test-config.py` 23/23、`test-software-catalog.py` 12/12、`test-installer.py` 4/4 及 Pre-ISO GStreamer 烟测全绿 | 已完成独立 60 GiB 空白盘 Calamares 安装、断 ISO 硬盘启动、无自动登录 `aunixtest` 登录、SSH/Bash/vim/Live 隔离/CLI、`Loupe`/`COSMIC Reader`/`COSMIC Player`（WAV+AVI 开箱播放）/`File Roller` 鼠标解压/`COSMIC Edit` + Fcitx5 `你好` UTF-8/`Orca` 默认关/禁睡与 EN+ZH 锁屏密码解锁全量实测；向 `D02` 交已覆盖的 M1-I01～I05，向 `D03` 交 50 项只读清单 |

**转入 W2**　A01～A03、B01、C01、D01 已交接。安装态验收按 D01 实际目标与目录推进。

<a id="wave-2"></a>

### W2 · 十一项基础能力，打通从源码到安装机的路径

[W2 详细排期与正式计划](v06-m3-wave2.md)维护任务顺序、交接产物、共享文件与实测前置。A04、A05 保留为分组名，下游引用指该组适用的全部子计划。

| 代号 | 主责与计划 | 依赖及工作 | 交付与验收 |
|---|---|---|---|
| A04a | auto-lang · [1354 公共语料](../../plans/archive/1354-m3-public-case-and-array-oracles.md) | A01。✅ **已交付归档**（`503ece8859`；`745 Case / 2859 检查`，补齐 23 Case/43 格及 8 个定长 `[N]T` 正反例） | 四端按独立预期实跑 `79/79` 通过；`1168.closure-shared-capture-counts` AC 锁具名拒绝 `mn.unsupported.capture` |
| A04b | auto-lang · [1358 基础语义（已归档）](../../plans/archive/1358-m3-scalar-expression-and-text-boundaries.md) | A04a。补表达式、控制流、位宽、浮点与文本 | 同源求值顺序、结果及失败边界有实证（`a46611a9b2`，`+57` 项三端实证；`guarded_fdemote` 溢出修复） |
| A04c | auto-lang · [1359 数组与切片（已归档）](../../plans/archive/1359-m3-array-slice-and-store-parity.md) | 先独立修旧材料路径，后接 A04a、A04b 的语料 | 长度、诊断、只读边界与恢复不退化（`91909b8f06` 隔离旧路径 + `93a04c7f51` 字面量 push/AGE `source.array-size`/Store 恢复/A2C 受控拒绝/`+32` 检查，`verify_1359.py` `24/24` + `5/5` 负控通过；关闭 `D-1348-01/02/03/05/06`） |
| A05a | auto-lang · [1360 借用与移动（已归档）](../../plans/archive/1360-m3-a2r-borrows-and-moves.md) | A01、A03。接收 A04c 的共享文件 | 嵌套行实跑通过，非法移后再读受控拒绝，切片逃逸诊断准确（✅ **已交付归档** `96a87a0788`：闭合 `D-1346-03`/`04` 与 `D-1347-04`，`+1` 070 `a2r`，`plan1346_dynamic_array_a2r` 8/8 + `plan1347_readonly_slices` 24/24，10 倍数 `cargo t all` 34/35 + `auto-media-core` 隔离重放 62/62 PASS） |
| A05b | auto-lang · [1361 异步捕获（已归档）](../../plans/archive/1361-m3-a2r-owned-async-captures.md) | **已完成**（`fa0d92328b` / 归档 `490d13dc95`）：修复 `av.parity.1090.owned-capture` `E0382`、`plan1361_owned_async_capture` `5/5`、`case-a2r-language-parity` `621/621`、`ace-a2x` `710/710` | 拥有捕获的真实 Rust 产物、等待、清理与失败反例成立（见 W2 路线记录） |
| B02 | auto-ui · ✅ 已归档 · [UI-250 AV 独立窗](../../../../auto-ui/docs/plans/archive/250-m3-linux-av-window.md) | **已完成**（合入 `e994eb38` / 归档 `ba049c01`；规范 [linux-av-session.md](../../../../auto-ui/docs/specs/runtime/linux-av-session.md)）：`plan250_linux_av_window` 3/3、`ace_node_desktop` 8/8、`tool_ops` 2/2；Aunix COSMIC/Wayland（`rustc 1.98.0`）实测 `--av-window independent\|rq` 交互 `0 -> 2 -> 重开 0` | 目标机实际输入改变状态、双实例与重开不污染、未启动 `rqhost` 具名拒、关窗干净退；记录既有多前已存在的 `topology_selection_is_explicit_and_named` (`run_vm.rs:2051`) 主干失败 |
| B03 | auto-ui 与 auto-lang · ✅ 已归档 · [UI-251 受检 A2R 预编译](../../../../auto-ui/docs/plans/archive/251-m3-a2r-linux-app-package.md) | **已完成**（合入 `826e74fd` / 归档 `35ed9c39`；规范 [linux-a2r-app-package.md](../../../../auto-ui/docs/specs/runtime/linux-a2r-app-package.md)）：`plan251_a2r_linux_package` 3/3、`ace_a2r_guest` 8/8+1I、`plan251_linux_a2r_guest` Windows 2/2 & Linux `.131` 3/3 | 空 `HOME` + `chmod -R a-w` + 无 Cargo/rustc 实机通过：`counter` (`b1bd69c7...`, `0->1` / `1->2`)、`inc2` (`e5fc9cd5...`, `0->2`)、`service-counter` (`cf8ff581...`, 无服务报错 / HTTP 200 `#1`)、10/10 变异拒与 V-05 回滚保旧 |
| B04 | auto-ui 与 auto-os · ✅ 已归档 · [UI-252 Unix RQHost](../../../../auto-ui/docs/plans/archive/252-m3-unix-rqhost.md) | **已完成**（合入 `bba9adc8` / 归档 `30035fa1`；规范 [rq-execution-input-and-host-services.md](../../../../auto-ui/docs/specs/runtime/rq-execution-input-and-host-services.md) §7）：`rqhost` 10/10、`client_entry` 2/2、`shm` 4/4、`linux_rq_clients` 3/3 | Aunix `auto-rqhost` (`b009be93...`, `$XDG_RUNTIME_DIR/autoos-rq` 0700/0600) 并发宿主 B02 AV + B03 A2R（`Counter: 2` / 关窗后 B03 续 `0->1->2`）、重复宿主 `0` 退出、末窗退出 `.seg` unlink、`SIGTERM` 死段经 `sweep_stale_segments` 自动清理 |
| B05 | auto-os 与 auto-man · ✅ 已归档 · [OS-099 启动与包清单](../../../../auto-os/docs/plans/archive/099-m3-linux-launch-and-package-consumption.md) | **已完成**（OS 合入 `2c69958a` / 归档 `0d30af3`、Man 合入 `9dfb24a1`；规范 [linux-app-launch.md](../../../../auto-os/docs/specs/release/linux-app-launch.md) & [linux-av-window.md](../../../../auto-man/docs/specs/cli/linux-av-window.md)）：OS `ace_host` 7/7 + `linux_pkg` 3/3、Man `plan005_av_ui_cli` 16/16 + `cmd_run` 2/2 + `tool_ui_ops` 1/1 | Aunix `ui-desktop --launch-installed counter` 在 `independent` & `rq` 双模式 XDG 隔离运行（`0->1`），10/10 变异前置拒，`auto-ace --av-window independent\|rq`（`.131` 离线委托 + `.142` `ui980` 实机 `0->2->0`）全过 |
| D02 | 发行仓 · ✅ 已归档 · [Distro-002 系统更新与双路径回退](../../../../auto-os-distro/docs/plans/archive/002-m3-system-update-and-recovery.md) | **已完成**（合入 `9e56e046` / 归档 `afe986fd`；复审 [002-system-update-and-recovery.md](../../../../auto-os-distro/docs/reviews/002-system-update-and-recovery.md)）：基于 D01 `47481ad0` / ISO `629564db...` 完成 `I01..I05`、`U01`、`R01..R03`、`F01`、`F02` | `U01` (`hello` gen 1->2 跨重启)、`R02` (`systemd-boot` 选 gen 1)、`R03` (gen 3 恢复且哨兵保持)、`F01` 断网报错 `nixos-install failed` 及重装冷启、`F02` 求值保护均通过；如实记录 `R01` 裸 `--rollback` 退出 `1`（记债），同步 `INSTALL.zh-CN.txt` L39 `--flake /etc/nixos#autoos` 显式通过 |
| D03 | auto-man · ✅ 已归档 · [Man-006 r7（已归档）](../../../../auto-man/docs/plans/archived/006-install-cli-and-nix-provider.md) | **已完成**（合入 `2aba94e2` / 归档 `d3fd8481`；规范 [nix-user-install.md](../../../../auto-man/docs/specs/software/nix-user-install.md)、[install-provider.md](../../../../auto-man/docs/specs/software/install-provider.md)、[software-baseline.md](../../../../auto-os-distro/docs/specs/software-baseline.md) §5）：`auto-man-install` 30/30 + `plan006_install_cli` 7/7 + `cmd_install` 3/3 | `.131` 真机 Nix 2.34.9 用户 profile 全生命周期（`install`/`upgrade`/`remove`/`state_changed`/代际）与 `.142` 默认发现 `/etc/autonix/software-catalog.json`（50 项、`unsupported_action`/`not_managed`/`unknown_id`/`inventory=[]`）全过 |

**退出判断**　最小样本必须能在 Linux 上分别辨认 AV、预编译 A2R 和真实 RQ 传输。B02～B05 的单项通过仍需在 W3 合起来验证。D02、D03 可在各自隔离的测试系统开展，系统代际和用户安装结果分别核对。 B10 的普通程序样本由 A01 和 B01 此时确定并采集基线，桌面比较等 W3。

<a id="wave-3"></a>

### W3 · 语言八项与平台、应用、镜像五项

[A06、A07 的并行顺序和交接](v06-m3-wave3-language.md)按 [Design 78 §9](../78-v06-aace-and-product-architecture.md#m3-wave3-language) 执行。A06、A07 在后续依赖中分别指下列四个子项，独立语言工作无须等待 Aunix 桌面验收。

[W3 联合排期](v06-m3-wave3.md)把 Notes 候选制备与安装态验收分开。先按[采用版本、服务和数据目录](v06-m3-wave3.md#readiness)核对打包输入，再按[八条产品记录](v06-m3-wave3.md#acceptance)验证实际运行。

| 代号 | 主责与计划 | 依赖及工作 | 交付与验收 |
|---|---|---|---|
| A06a | auto-lang · ✅ 已归档 · [1362 作用域、返回推导与递归](../../plans/archive/1362-m3-scope-return-and-recursion.md) | **已完成**（交付 `8dba699e55` / 合入 `2ca8446686`；规范 [language-parity](../../specs/auto-av/language-parity.md) §6.6、[矩阵](../../specs/auto-test-case/language-feature-matrix.md) PLAN-1362）：有锚点递归/互递归及函数值路径三端可执行，无锚点环有界 `resolve/source.inference`；块遮蔽、全路径首诊断言及 Script/普通 Auto/Unit 入口分层成立。14 新 Case × 三端共 42 RUN PASS，最终并集 AV 718、直接 AC 603、A2R 635 RUN，四职责组全 PASS；AV 组两条既有 PyTorch 墙钟 ERROR 隔离重放 PASS，横幅 FAIL 保留不充绿。 | 显式与推导签名相符，递归和互递归可执行，无解时有界拒绝（D-1144-02 八行三端逐条 PASS；Linux 专用 lane 未执行，交专用环境） |
| A06b | auto-lang · ✅ 已归档 · [1363 默认实参与高阶闭包](../../plans/archive/1363-m3-call-defaults-and-closures.md) | **已完成**（交付 `c3dffdbd20` / 合入 `44ef4ac473`；规范 [closure-environments](../../specs/auto-av/closure-environments.md)、[矩阵](../../specs/auto-test-case/language-feature-matrix.md) PLAN-1363）：默认实参只在缺席时调用者求值一次、显式覆盖不执行默认、命名源码序、重复/漏必填/未知名与默认引用形参诊断三端成立；高阶转交环境独立、owned-text 成功/失败释放、同步借用允许/逃逸拒绝，Shared writer/reader/creator 与 bool 自引用 RHS 在 AV/A2R 成立；直接 AC 保留有限域拒绝，A2R owned-Borrow debt 不放宽。14 新 Case × 三端共 42 RUN PASS，最终并集 AV 732（730 PASS/2 ERROR）、AC 617、A2R 649 RUN；AV 两条既有 PyTorch 墙钟 ERROR 隔离重放 PASS，横幅 FAIL 保留不充绿。 | 实参求值顺序与次数可观察，高阶捕获隔离/非法逃逸/环境回收有正反控；A2R 多闭包共享标量捕获闭合，A2R owned-Borrow 与直接 AC Shared/Borrow 具名边界保留；Linux 专用 lane 未执行 |
| A06c | auto-lang · ✅ 已归档 · [1364 泛型约束组合与分派](../../plans/archive/1364-m3-generic-constraint-composition.md) | **已完成**（交付 `fcaae470f6` / 合入 `936b871867`；规范 [language-parity](../../specs/auto-av/language-parity.md) PLAN-1364、[矩阵](../../specs/auto-test-case/language-feature-matrix.md) LFM-09）：多形参各自单槽与 `type Both as First, Second` 多遵从成立，单参多约束列表未新增；继承 `Derived: Base` 传递闭包覆盖记录模板解析期/延迟实例与合成嵌套记录。三端 9 新 Case × AV/AC/A2R = 27 RUN PASS（逐项 ≤1.661s）；最终 AV 741/741 PASS、AC 626/626、A2R 658/658（候选基面），六个受影响 Rust 组 + 两个旧集成组 PASS；首红 AV 3 条既有 PyTorch 墙钟 ERROR 隔离重放与 AV 全组重放 741 PASS，`--timings` 既有报告器 KeyError 保留。 | 缺任一约束可辨，具体实例/方法不串用；`D-1163-02` 仅 `1088.dispatch-owned-multiple-methods` 分派行关闭（其余 4 行 OPEN），`D-1144-01` 与 2 条 AC SKIP 未放宽；Linux/WSL 未验交专用环境 |
| A06d | auto-lang · ✅ 已归档 · [1365 编译期错误与预算](../../plans/archive/1365-m3-comptime-diagnostics-and-budgets.md) | **已完成**（交付 `81242f3fda` / 合入 `d8b7f4774c`；规范 [source-query-integration](../../specs/auto-cte/source-query-integration.md) SD-02、[矩阵](../../specs/auto-test-case/language-feature-matrix.md) LFM-15）：在 `16_comptime/evaluation-macros.case.ad` 新增 5 例（共 26 例，AV/A2R/A2PY 各 26/26 RUN PASS、AC 25 RUN PASS + 1 `1091.readonly-module-value` `D-1144-C1` SKIP），覆盖 `42→43` 改参、`#if` 未选含 `print` 的 `#{ helper() }` 分支无副作用、选中分支 `resolve`/`cte.capability/denied`、前置 UTF-8 注释偏移定位与有限递归/循环预算合法对照；`crates/source-cte/tests/plan1365_ct_recovery.rs`（4/4）与 `plan966_ct_product.rs` 验证五类负控与同 `CtService`/共享 `store_root` 的 A→B→C→D→E 撤权/恢复/重试不串态，职责组 `ace-comptime`（140/140）、`ace-source`（1430/1430）、`source-cte-936.suite.ad`（14/14）及 `ace-av`（2587/2589+2 `<10s` 隔离 PASS）通过 | 选中路径、能力拒绝、预算、源位置和修正重试符合合同（交 A09 最小复现与跨端阶段对照，Linux/WSL 交专用环境） |
| A07a | auto-lang · ✅ 已归档 · [1366 包身份与可见性](../../plans/archive/1366-m3-package-identity-and-visibility.md) | **已完成**（交付 `52bf4d40bf` / 合入 `13806d3e0f`；规范 [language-feature-matrix](../../specs/auto-test-case/language-feature-matrix.md) LFM-03/06/16、[language-parity](../../specs/auto-av/language-parity.md) PLAN-1085、[债务台账](../../plans/KNOWN-DEBT-AND-RISKS.md) `D-1347-01/02` CLOSED）：无状态同名双包 `unit_key`/`fn_symbol` 隔离、别名互换与输入次序无关；修复 `public_target` 经别名间接重导出私有项归因并移除 `Target::Spec` 旁路；闭合 `D-1347-01`（双 `int`/`byte` List/Slice 导出、显式 `[]byte` 字面量定型与 `list<u8>`/`list<i32>` 失配诊断，保留无注解 `List<int>`）与 `D-1347-02`（`av.parity.1124.json-csv-packages` 四端 AV/AC/A2R/A2PY PASS + 用户私有同名 `spec` 拒绝）。七个职责组（6 PASS，`ace-av` 7 项并发 `<10s` 壁钟断言 `-j 1` 重放 `9/9` PASS）与四端语料（AV `730/732`+2 PyTorch 隔离重放 PASS，AC `617`，A2R `649`，A2PY `660`）已验 | 同名包隔离，私有与间接重导出声明不越界，跨包调用与四端 `1124.json-csv-packages` 实跑闭合 |
| A07b | auto-lang · ✅ 已归档 · [1367 全局初始化与所有权](../../plans/archive/1367-m3-global-initialization-and-ownership.md) | **已完成**（交付 `7e85c42a02` / 合入 `30fced07f9`；规范 [language-parity](../../specs/auto-av/language-parity.md) PLAN-1085、[矩阵](../../specs/auto-test-case/language-feature-matrix.md) LFM-03/16）：完成 `11_modules/imports-globals.case.ad` 23 例 × AV/AC/A2R = **69 格守恒（47 RUN + 13 AC SKIP + 9 A2R UNDECLARED）** 及双负控验证，`av.parity.1122.legacy-global` 单列（AV/A2R/A2PY PASS、AC `D-1144-C1` SKIP）；`crates/av/tests/cases/module_packages_960.rs::packages_1367_*`（3/3）实证前向/钻石单次初始化（`"aba"`/逆序同 `input_hash`/复跑空 trace）、有状态双包 `one::values`/`two::values` 独立槽、`source.module-cycle`/`source.module-init-cycle`、失败候选 B 标量与 owned `Str` 零泄漏回滚（`arena.live()==0`）、旧代 A 与事务回滚不破坏、`PackageStore::restore` 与 C（2.0.0）冷恢复及移动陷阱/回填/替换释放；冻结组 `ace-source`（1430/1430）、`ace-av`（2592/2592）与 4 车道（AC 622/622、A2R 654/654、A2PY 665/665、AV 735/737 + 2 PyTorch 隔离 PASS）全绿 | 初始化顺序和失败回收已验，13 条 AC 跳过（`D-1144-01`/`1262`）与 9 条 A2R 未声明（1262 非标量全局边界）已分别登记并交 A08/A09 |
| A07c | auto-lang · ✅ 已归档 · [1368 公开标准库与 JSON、CSV](../../plans/archive/1368-m3-stdlib-surface-and-json-csv.md) | **已完成**（交付 `48efc88777` / 合入 `7fdf01cae9`；规范 [矩阵](../../specs/auto-test-case/language-feature-matrix.md) LFM-16、[数据规范](../../specs/ace-migration/m2-stdlib-data.md)）：完成 `packages/stdlib.rs` `139` 项（含 `131` 装配+opt-in 零双向缺口与 `8` 非装配切片）+ `adapter.rs` `2` 迁移嫁接容器双向对账、3 项清单负控与 `legacy-native-library` `54/54` ID 守恒；新增 `json-csv.case.ad::100/110`（四端全 PASS）及 `plan1124_json_csv::plan1368_v02..v05`（重复键改型、尾随错误再读、CRLF→LF、非 ASCII 单标量分隔符、UTF-8 字节 vs 标量数门禁恢复与 1366 边界对齐）；冻结组 `ace-stdlib`（2/2）、`ace-av`（2596/2596）与 4 车道（AV 739/739、AC 624/624、A2R 656/656、A2PY 667/667）全绿 | 已向 A07d 交三行模块清单，独立登记 `ace-stdlib-full` `22/23` 既有时间窗低 32 位符号窗口问题 `D-1368-01`（交 A08）与未验 Linux/WSL 腿（交 A09） |
| A07d | auto-lang · ✅ 已归档 · [1369 文件和网络的平台行为](../../plans/archive/1369-m3-stdlib-file-and-network-parity.md) | **已完成**（交付 `b7ee185bbf` / 合入 `607ec937fa`；规范 [m2-stdlib-io](../../specs/ace-migration/m2-stdlib-io.md) §6.1、[m2-stdlib-network](../../specs/ace-migration/m2-stdlib-network.md)）：完成 `std.file`/`std.path`（`sys_d01_d06_1064::plan1369_*`：四端同源含 NUL 6B 磁盘回读、`exists`/`size`/`read_bytes` 空缺区分、`canonicalize` 空串与坏父写 `-1`、`replace_atomic` 失败保旧 `"OLD"`→`"NEW"`、重开清理零句柄残留及权限恢复）与 `std.httpclient`（`httpclient_1184::plan1369_*`：四端同源对独占 `127.0.0.1:0` 服务 9 请求分段/分块/HEAD/204/冲突 `-8`/截断 `-9`/超时 `-6`/早关 `4/4`/恢复与无权零建连）；冻结组 `ace-av`（2600/2600）、`ace-native`（540/540）与 `ace-stdlib`（2/2）全绿 | 已向 A09 交四端实证与 Linux/WSL Windows 排除项（归专用 Linux 环境复验） |
| B06 | auto-ui · [UI-261 桌面输入与文件服务](../../../../auto-ui/docs/plans/archive/261-m3-desktop-input-and-file-services.md)（已归档） | B02、B04。两种窗口上验证字体、中文输入法、焦点、剪贴板、拖放、文件对话框 | 实测组合、取消、提交、切窗、复制粘贴、选取与取消。文件对话框必须返回真实路径，截图不足以确认成功 |
| B07 · [Man-009](../../../../auto-man/docs/plans/archived/009-m3-public-av-a2r-rq.md) | auto-man、auto-ui 与 auto-os · 公开入口联调 | B02～B05。通过选定入口将 AV、A2R 分别接到独立窗及 RQHost。核对前后端实际装配 | 最小组件四种路径都能追到事件执行者。无效参数、未提供模块、重复实例、失联均有预期，Windows 入口交 UI-278，x86-64 安装入口交 OS-102/106/107 |
| D04 · [OS-106](../../../../auto-os/docs/plans/archive/106-m3-first-integrated-image.md) | 发行仓 · 首份应用集成镜像 | D01、B05、B07 与两款应用的可打包候选。装入运行库、宿主、启动器入口和 Counter、Notes 的预编译包及其实际服务。开发工具按开发配置另装 | 空盘安装后从菜单启动，可核对清单和产物。把安装态交 C02、C03，应用变更按采用提交重打包 |
| C02 · [OS-107](../../../../auto-os/docs/plans/archive/107-m3-counter-installed-matrix.md) | auto-os · Counter 与 Notes 安装机八格 | C01、B07、D04。先用 Counter 排除宿主与部署错误，接 B06 实测 Notes 中文、附件、拒写与恢复 | 按 §2.2 分窗、分后端记录实际计数序列、键盘激活、焦点、实例隔离、重开和进程回收 |
| C03 · [Notes-010](../../../../auto-notes/docs/plans/archived/010-m3-notes-installed-recovery.md) | auto-notes 与 auto-os · Notes 全路径 | 接 C01 后先准备应用候选交 D04。Spark 先独立完成四格开发验证，安装态归 OS-107。[应用声明](../../../../auto-notes/pac.at) 默认 Vue 和 Rust API。显式核对预编译的多单元受检入口、资源服务与实际调用，避免误验默认路径 | 按 §2.2 验中文、搜索、保存失败、再试、重开与恢复。同步核上传或资源入口、关闭后文件和端点释放 |

**退出判断**　语言线按八案分别核验成功、拒绝、实际消费者和剩余差异，向 A08、A09 交接。应用线在同一候选上逐格留存真实业务、执行后端和清理证据。记录同源构建时间、包大小、首帧、首次交互与峰值内存，分别列出 AV 开发和 A2R 安装态的可比项，供 M8 重验。若 Notes 失败，先在 Counter 或最小用例定位共享问题，再由原应用重验。任何需要改公共启动、装载或存储路径的修复，都重放受影响的已通过格。首批未通前，下一批只做独立能力准备。

<a id="wave-4"></a>

### W4 · 十二项语言、平台与系统应用交付

A08 承接 A03 与 A05～A07，按[设计 §10](../78-v06-aace-and-product-architecture.md#m3-wave4)和[并行分工](v06-m3-wave45.md#writers)推进。以下四款系统应用已按 C01 入选。C04～C07 可并行使用本机入口，OS-108 接 W3 安装机八格后在待冻候选实测整条链路。基础必要功能缺失时，先补应用能力再验 Linux。

| 代号 | 主责与计划 | 依赖及工作 | 交付与验收 |
|---|---|---|---|
| A08a | auto-lang · ✅ 已归档 · [1370 异步任务、捕获与取消恢复](../../plans/archive/1370-m3-async-task-cancellation.md) | **已完成**（交付 `b342c21b19` / 复审 `370b3a8e7d` / 合入 `a335a06856`）：4 个 Rust 测试 + 4 个作者语料例，覆盖真实挂起、取消后独立重试、泛型异步体调用与借用边界。 | 六组冻结并集 **5919/5919 PASS**；D-1145-06/D-1148-01 CLOSED；A2R 仍 2 例未声明，记录与 47 例台账交 1374/1375。原批次 34/35。S-07 摘要失配经独立修复，1400 整批 35/35 复验关闭。 |
| A08b | auto-lang · ✅ 已归档 · [1371 生成器挂起、移交与关闭](../../plans/archive/1371-m3-generator-ownership-and-close.md) | **已完成**（交付 `e361073e5a` / 复审 `0d246896f5`）：新增双实例交错、最终持有者与负控测试 2 例，核验调用方 List 移交和最终释放。 | 六组冻结并集 **5922/5922 PASS**；控制流套件 15/15；D-1163-02 三条 1089 行 CLOSED；`close-finally-once` 直接 AC SKIP 保留（D-1371-01）交 1375/1372。 |
| A08c | auto-lang · ✅ 已归档 · [1372 跨帧错误、写回与清理](../../plans/archive/1372-m3-error-unwind-and-writeback.md) | **已完成**（采用 `5c3f0d1b2f` / 正式复审 `a2e82507f4` / 复审记录 `24eb8597af`）：跨帧 `mut` 写回先提交到调用者槽再释放其余局部，故障提交仍完成帧清理；8 个 AV 新测 + 2 个既有扩展，共享 `av.parity.1372.cross-call-finally-cleanup` 四端新例。 | merge 冻结并集 **8176 executed / 0 FAIL / 0 ERROR / 23 既有 ignored excluded**（ace-av 2624、native 540、a2x 713、lowering 12、source 1431、adapters 129、四端 753/636/670/668）；965 另有 15/15 PASS；`D-1145-05`、`D-1163-02` CLOSED；`D-1372-01` 包装器债留 owner。 |
| A08d | auto-lang · ✅ 已归档 · [1373 FFI 回调租约与时钟边界](../../plans/archive/1373-m3-ffi-callbacks-and-clock.md) | **已完成**（交付 `784ad3ea8b` / 合入 `652bc3a5a6`）：两处时钟判断只按高字/close，低字全位型；AV 回调补代际回收、失败原子性、旧 token 拒绝与同线程旧帧快照回退。 | 固定位型/实钟 1293、9140 与完整 `ace-stdlib-full` 23/23 PASS；冻结并集 3153/3153 PASS；D-1368-01 关闭，规范/租约与证据交 1374、1375。 |
| A08e | auto-lang · ✅ 已归档 · [1374 异步 FFI 完成、取消与迟到结果](../../plans/archive/1374-m3-async-ffi-terminal-states.md) | **已完成**（交付 `546491ea83` / 正式复审 `1883aee290` / 合入 `8e550884fe`）：AV 取消/迟到 A/B 交错、cancel flag 保活与 port tombstone 回收；AC PE 256 槽 generation/超时/复用；C importer 修正 plain async fallible 无同步 out 指针。 | 冻结并集 **4369 executed / 0 failed / 16 existing ignored excluded**（auto-bindgen 48、ace-av 2614、ace-abi 454、ace-native 540、ace-a2x 713）；V-06 Win64 回执负控通过，Linux/AArch64 未测；L-06 保留，交 1375、1376、1377 与 M6。 |
| B08 · ✅ 已归档（Spark ARM64） · [Term-030](../../../../auto-term/docs/plans/archived/030-m3-shared-linux-pty.md) | auto-term、auto-os-config 与 auto-ui · PTY 服务 | **Spark 已交付**（`auto-term` `d75a00ba` / 归档 `1704037`、`auto-lang` `0d6835774`、`auto-ui` `2533efae`；`SD-01` 已落盘）。无 `libautoterm_engine.so`，两方共用 `libautoterm_core.so`（`de5be768...`）与 22 符号 C ABI。 | 双消费者 15/15 隔离实测（含 `../lib` 0444 布局与缺/错/相对库负控）、`linux_pty` 7/7、`engine_ffi_integration` 5/5 全过；Aunix x86-64 V-04 与 Windows 4 例原生回归待目标机回验 |
| B09 · 已归档（Spark） · [UI-286](../../../../auto-ui/docs/plans/archive/286-m3-graphics-media-devices.md) | auto-ui · 图形与媒体平台 | B02、B04 的本机证据已交。B06、W3a/b 接手实测目标图形设备、字体缩放、图像和媒体服务 | 可识别实际渲染设备。验缩放、连续重绘、播放与停止、设备不可用和关窗释放。软件渲染结果单列，不能冒领硬件加速 |
| C04 · [Explorer-009](../../../../auto-explorer/docs/plans/archive/009-m3-explorer-a2r-file-flows.md) | auto-explorer · 文件管理 | C01 和本机文件服务。适配本机文件、路径、权限、冲突与菜单关联 | 中文路径创建、复制、重命名、打开、拒绝写入、冲突取消和重开均符合预期，失败不损坏原文件 |
| C05 · [Term-031](../../../../auto-term/docs/plans/archived/031-m3-terminal-installed-shell.md) | auto-term · 终端 | C01 和已交 B08。适配真实 shell 与应用生命周期 | 从指定目录启动，输入输出、缩放、中断和退出可用，重开无遗留会话 |
| C06 · [Launcher-005](../../../../auto-launcher/docs/plans/archive/005-m3-launcher-activation-and-refresh.md) | auto-launcher · 启动器 | C01 和本机应用样本。读取真实隔离清单，调用 Linux 启动入口 | 搜索、选择、启动、聚焦、卸载后刷新。失效入口可诊断，无重复进程或错误实例 |
| C07 · [Config-018](../../../../auto-os-config/docs/plans/archive/018-m3-settings-persistence-and-pty.md) | auto-os-config · 设置 | C01 和已交 B08。按同一配置和 PTY 接口适配读取、写入、应用与恢复 | 普通用户可修改已承诺项并在重开后读回。非法配置、权限不足和中断均保留可用值 |
| D05 | auto-man · [复用 Man-007](../../../../auto-man/docs/plans/archived/007-install-app-and-featurepack.md) | 接 D03 和 006 接口验原生双入口及隔离任务。真实 Nix 系统操作交 OS-108、109 | 搜索、预览、安装、更新、卸载与 CLI 对账。提交后关窗任务继续，重开不重发，崩溃后回读真实结果。仅核 M3 所需 Linux 范围，Windows 008 独立 |

**退出判断**　OS-108 在冻结前用普通用户完成两条跨应用流程，OS-109 在冻结介质上复验。该要求只约束发行验收。第一条从 Launcher 启动 Explorer，在所选目录打开 AutoTerm 并核对文件结果。第二条经软件管理安装、更新并卸载未预装的用户范围 Nix 软件，预装项保持只读。Notes 和设置的数据兼容在系统代际变更后另验。清单调整时先明确替代场景和审批依据。与部署无关的应用增强不进入这两条流程。

<a id="wave-5"></a>

### W5 · 五项收口，三个应用选配项本期不入选

A09 按[设计 §11](../78-v06-aace-and-product-architecture.md#m3-wave5)接收 A01～A08。三个子项均须验收，按[同版顺序](v06-m3-wave45.md#freeze)办理。逐行核值、副作用、诊断、清理和适用性。冲突回原实现修复，禁止扩大跳过。B10 比较构建、启动、峰值内存和包体积，GUI 可比时再量首帧与事件时延。

| 代号 | 主责与计划 | 依赖及工作 | 交付与验收 |
|---|---|---|---|
| A09a | auto-lang · ✅ 已归档 · [1375 语料差集、历史债务与 Gen1 对账](../../plans/archive/1375-m3-corpus-and-gen1-reconciliation.md) | **已交付**（代码候选 `9dc0f8c675` / 复审 `2c0ef14e3a` / 合入 `b53f9fb2db`）：47 文件 / 821 Case / 3104 检查；W3→候选 +16 行/5 新 Case，A01→ +320 行/84 净新 Case。 | Gen1 单代 **553 PASS/50 FAIL/149 named_gap/69 排除/0 adapter_error**；931 5/5 FAIL；四平台 3104×4=12416 UNVERIFIED 预清单交 1376/1377；D-1375-01/02、D-1361-01、D-1346-01 仍 OPEN；不宣三代认证。 |
| A09b | auto-lang · ✅ 已归档 · [1376 Windows 三端同版复验](../../plans/archive/1376-m3-windows-three-backend-acceptance.md) | **已交付**（代码候选 `9dc0f8c675` / 复审 `30e09822fa` / 合入 `9b0293f67a`）：与1375同版 821 Case/3104 检查。 | Windows x64 三组：AV 752 PASS+1 已知墙钟 ERROR（隔离 PASS）、AC 636 PASS、A2R 670 PASS；stdlib 首红后23/23 PASS、1369四测4/4、ace-av2624/ace-abi454/A08七组全 PASS；PE x64实测、V06错平台拒绝；D-1375-02等 OPEN。 |
| A09c | auto-lang · ✅ 已归档 · [1377 Aunix 三端语言与标准库复验（已归档）](../../plans/archive/1377-m3-aunix-language-and-stdlib.md) | **已交付**（独立复审 FINAL PASS；最终提交 `e0b7ef36d1`）：r5在1377内修复原67 FAIL（Python3.14 env / AC capture诊断 / scalar trap与entry / AV stage），1378新delta缺口经用户waive。 | Aunix x86-64 language 2174行 **2059 PASS / 0 FAIL / 115 SKIP**（原1992 PASS与115 SKIP保留）；stdlib17/17、hello/repl/discover/tests全绿；Windows infra-fixed139、ace-native540 PASS；7组责任回签。见 [报告](../../reports/plan-1377.md)。 |
| B10 | auto-lang 与 auto-ui · [1378 直接 AC 同源对照与 Counter 桌面调查（已归档）](../../plans/archive/1378-m3-native-comparison-and-counter.md) | 已归档：x86-64 控制台同源对照完成；桌面 AC 首阻断静态定位，GUI 未验。 | ✅ **已交付**（复审 `reviewer-1378` final pass；测试候选 `12b0d32d61`；合入 `44f2a0a9c5`）：hello 4/4、1078/1085 三端 6/6 与成本/体积边界；ARM64 未验交 S3e。见 [报告](../../reports/plan-1378.md)。 |
| C08 | **M8 后再评估** · AutoJade（jade-edit） | C01 入选、W3 四格、B06。大工程与复杂编辑 | 打开工程、编辑中文、保存、重新加载和错误恢复，记录冷启动与编辑响应 |
| C09 | **M8 后再评估** · auto-reader | C01 入选、W3 四格、B06。文档与阅读状态 | 打开指定格式、搜索、翻页、恢复阅读位置。损坏文件可恢复，退出释放句柄 |
| C10 | **M8 后再评估** · 入选的媒体或系统工具仓 | C01 入选、W3 四格、B09。先选一个能代表主要平台风险的产品 | 媒体验打开、播放、暂停、切换、停止与设备丢失，系统工具验真实数据、刷新与关闭。若选多个独立产品则重新估算 |
| D06 · [OS-108](../../../../auto-os/docs/plans/archive/108-m3-release-candidate-freeze.md) | 发行仓与 auto-os · 冻结发行候选 | D02～D05、C01 确认的全部应用、B09 和 A09 的采用版本。核对源码、依赖、入口、运行库、菜单、文件关联与恢复包 | 交付同版候选 ISO、应用包、工具链、清单和校验值。留用的 COSMIC 软件逐项说明。安装、更新和回滚的起止版本都能取得 |

**退出判断**　C08～C10 在 C01 选版时裁定，可随各自依赖提前准备。未选的应用不计为已交付。入选后与其他应用一样阻塞 D06。B10 允许明确报告桌面 AC 尚未可用，已承诺的直接 AC 语言行为、AV 开发及 A2R 产品结果仍须通过。

<a id="wave-6"></a>

### W6 · 三项联合验收

| 代号 | 主责与计划 | 依赖及工作 | 交付与验收 |
|---|---|---|---|
| J01 | auto-lang · ✅ [1418 语言候选签收（已归档）](../../plans/archive/1418-m3-language-candidate-acceptance.md) | A09、B10、D06。已按 `d06-r05` 源钉版（`auto-lang=6766cd8286`）核对分母与映射，并在实测 `e8fbe95a9e` 及落主 `97e2fb4d0c` 实跑 | **J01 语言签收完成、独立复审 final pass（`14923c75`）并归档**：[报告](../../reports/plan-1418.md)、[复审](../../reviews/plan-1418.md)。Aunix 语言 12 批最终轮 2059 PASS/0 FAIL/115 SKIP、stdlib 17/17；Windows AC 636、A2R 670 全 PASS，AV 按同 `source_state` 753/753 逐键 PASS 并集收口（单次整组 `gate_passed=true` 未取得，保留 OPEN `D-1129-04`，复审范围裁定）。D06 钉版差额与 J03 联签均明确移交，**J03 联签待 PLAN-1419**（联签本身未完成）。M4～M7 交接见报告 §7 |
| J02 · [OS-109](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) | 发行仓与 auto-os · 安装态签收（已归档） | D06。基线 `d06-r03` 11 个安装/恢复键通过；C07-A 原首败由 PLAN-020 修复并重冻 `d06-r05` 重验关闭 | **已归档 6/6**（`auto-os@15cf838`）：新暴露主题回读与系统信息为空及 `OS109-HANDOFF-OPEN-ITEMS` 按用户 2026-12-23 裁定转交 1419，均保持开放/未验/受阻（归档不等于安装态全绿） |
| J03 | auto-lang 牵头 · ✅ [1419 跨仓同版联签（已归档）](../../plans/archive/1419-m3-joint-milestone-signoff.md) | J01、J02、D06 `d06-r05`。已按 2026-12-23 四项用户裁定完成 50 主项清点、13 仓锁定、V-01～V-05 负控、`cargo t all` 与 ACE 增量复验 | **M3 有条件联合签收、独立复审 final pass（`f6b7b158`）并归档**：[报告](../../reports/plan-1419.md)、[复审](../../reviews/plan-1419.md)。`cargo t all` 34/35（`D-BATCH-1419-AAC-ROADMAP-PIN` 后由 1445 修复、1420 复验关闭）、`ace-syntax` 185/185、`ace-source` 1,449/1,449 PASS；全部开放/未验/受阻项原态交 M4。**本次联合收尾采用 `v0.6-M3.5`，未发正式 `v0.6`** |

**候选变更规则**　J01 与 J02 可以在不同环境并行。若修复改了 ABI、工具、运行库、宿主、应用包或 ISO，先更新采用清单，按影响范围重做 A09、D06 和相关验收。未变输入可复用，旧候选的结果不得直接移给新产物。

## 4. 第一批执行入口与交接

| 责任线 | 起点 | 关键约束 |
|---|---|---|
| 语言 | [公共语料](../../../crates/auto-lang/test/cases/language.suite.ad)、[固定组](../../../scripts/test-groups.toml)、[Linux 专组](../../specs/auto-test-case/ace-linux-suite.md) | `case-av-language-parity`、`case-ac-language-parity`、`case-a2r-language-parity` 分开对账。直接 AC 与 AAC Gen1 分开。Q1 结项后按采用版本复核命令 |
| 宿主 | [AV 实窗测试](../../../../auto-ui/crates/auto-ui-runtime/tests/ace_node_desktop.rs)、[A2R 模块](../../../../auto-ui/crates/auto-ui-runtime/src/ui/ace_a2r_guest.rs)、[桌面装配](../../../../auto-os/host/desktop/src/ace_host.rs) | 先查 Windows 条件、隐式编译、目录写入、路径后缀和实际发现数。Linux 需要真实 Wayland 输入和目标进程证据 |
| 应用 | [Linux 分期研究](../../../../auto-os/docs/research/apps/linux-mvp-priorities.md)、[Counter 旧验收器](../../../../auto-os/scripts/tests/verify_linux_counter.py)及应用各自的业务测试 | 旧验收器只能核对记录。每项都要实际启动、输入、观察和回收，跨仓修复回原应用复验 |
| 发行 | 发行仓 `scripts/check-config.sh`、`scripts/test-installer.py`、`scripts/build-iso.sh`、`docs/verification/M1-CHECKLIST.md` | 测试盘与用户环境隔离。脚本检查、Live 运行和目标机验证分开记。品牌预览不得替代空盘与恢复 |
| 并行专项 | [ROS2 SDK](ros2-sdk-delivery-roadmap.md) | 1339～1345 已归档。1018 → 1019 可与 M3 并行，1011 等 Linux UI 与真实对端，1012 等 Aunix 候选和 ARM64 实板。四份计划不计入上述 50 项，M8、M13 和最终联验按专项交接 |

**从本页进入正式计划**　语言线 A01～A09 及 B10 共 25 案已归档。J01、J03 由语言仓取号，J02 由发行仓与 auto-os 承接。[1421 固定组准备与计时](../../plans/archive/1421-windows-fixed-case-replay-and-timings.md)处理 D-1372-01 和 D-1385-02，不增加主线分母。后续每项在开工前写清被测提交、依赖、可重复命令、正反例、应用或平台边界和失败回流。Lang 仓各计划独立工作树，证据登记在专属 `D:/autostack/plan-artifacts/plan-<NNN>/`。实施、独立复审、合并按各仓流程进行。

**验证节奏**　开发按实际修改选择完整职责组与必要消费者，公共用例由原入口重放。语言仓里程碑在主检出按批量台账单实例运行 `cargo t all`，另外核对 ACE 常规组与全量未覆盖的必做项。正式性能、图形全量分别安排独占窗口，不附加到每个 Plan。首败、排除、未执行和复验分列，保留准备、发现、执行和清理用时。归档时把必要结论与可复验输入写回正式计划，清理本计划材料，最终发行物按发行仓流程保存。
