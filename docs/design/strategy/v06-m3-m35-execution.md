# M3 与 M3.5 未完成计划和执行顺序

2026-12-21 · 第 3 版 · [Win 接手入口](#win-start) · [M3](v06-m3-delivery-roadmap.md#windows-allocation) · [M3.5](v06-m35-delivery-roadmap.md#dispatch) · [Spark](#spark) · [Windows](#windows) · [Aunix x86-64](#aunix) · [交接表](#handoff)

**22 份未完成，Spark 9 份，Win 13 份。** 现有执行者优先继续手里的计划。Spark 的 Term-031、Config-018 可以并行开工。Win 先由 1401 分发候选，同时准备四条验收线及 UI-261 的桌面场次。下表列执行顺序，不启动新会话或授权发布。

<a id="win-start"></a>

## Win 端接手入口

**先读本文 §3、§4 和 §5 的[分平台交接表](#handoff)，再从 [1401 · W4](../../plans/1401-m35-windows-milestone-signoff.md) r4 的 T-03 继续。** 本页给出 M3 与 M3.5 的计划、依赖和本批移交项。具体输入、测试命令、反例和验收标准见各接收计划的 §5～8，已验范围与首败见 §9。UI-261 使用 §4～6。旧记录与修订冲突时使用最新修订。

1. **同步和选版**　在 Win 主机按 §6 核九个独立仓的默认分支、上游与本地改动。对干净主检出逐仓执行 `git pull --rebase`，保留在途工作树。记录本机实际采用的完整 SHA、锁、工具与产物摘要。对照 AutoOS 的 `git ls-tree -r HEAD -- apps`，将独立产品版本和组合版本分列。使用已有的计划专树，先核基面差异。
2. **核清验证范围**　查看 1401 §9 的「T-03 前置清点 · 合并版 delta08」及其后修复记录。历史表位于 Win 本机 `D:/autostack/plan-artifacts/plan-1401/auto-lang/r01/delta08/`，原有 271 个检查键（W1 47、W2 45、W3a 59、W3b 120）。先核原表摘要。若缺失，按 1401 §5～6 用已采用提交、来源计划及归档记录重建。旧表尚未冻结，不能用行数推算通过数。
3. **分派与去重**　按来源、提交、目标、场景和检查名映射 §5。17 个移交键中，6 个 W 和 10 个 A 由 Win 端按阶段接收，S5b-K 留在 Spark。一个移交键可能覆盖多条检查，已有同版结果核实后复用，新增或变化项单列。M3 安装项走 §4，独立 WinGet 业务见 [Man-008](../../../../auto-man/docs/plans/008-install-windows-winget.md)。二者均不整体并入 W4。
4. **先做可执行部分**　1401 分发同版候选后，W1、W2、W3a、W3b 可并行。已有输入可先准备，正式结果按冻结版复核。UI-261 的 M3 现场另排。Windows 主机只跑原生项目，Linux x86-64 目标在 Aunix 来宾执行，真实窗口错峰。某款应用尚缺包、宿主或服务时，标明缺件与提供方，继续其余可验项。

| 第一批接收方 | 先做哪步 | 本轮重点 |
|---|---|---|
| [1399 · W1](../../plans/archive/1399-m35-windows-language-aac-acceptance.md) r3 | 已归档 | 语言、标准库、AAC 与 1413-W 四组（`3d0aafb620` 全绿 47/47 + `1413-W` 通过） |
| [1400 · W2](../../plans/archive/1400-m35-windows-native-abi-acceptance.md) r3 | 已归档 | Win64 ABI、链接、缓存与 DLL（`3d0aafb620` 全绿 47 PASS + 1 N/A；`D-1400-08/09/10` 闭环 + `cargo t all` 35/35） |
| [UI-278 · W3a](../../../../auto-ui/docs/plans/278-m35-windows-ui-desktop-acceptance.md) r4 | T-02、T-05 | A/B/A、真实 DPI、双实例和恢复。另核 B07-W、B08-W 的 4 例、B09-W 的 6 例、D05-W 宿主与 S5b-W |
| [OS-102 · W3b](../../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md) r3 | T-02、V-09，分批接 T-07 | Aunix/x86-64 非图形检查、Wayland、B07-A 最小包、B08-A、B09-A 与 S5b-A。T-05/06 接 OS-100 H3，完成现场 H4 |
| [UI-261 · M3 B06](../../../../auto-ui/docs/plans/261-m3-desktop-input-and-file-services.md) r3 | T-05 | 真实 COSMIC 的输入法、剪贴板、拖放、文件对话框及缩放指针命中。回交 OS-107、OS-108 |

**结果回传**　每条检查保留 `key,owner,candidate,status,evidence`，另记系统与架构、执行命令、退出码、实际分母、首败、修复和复验。未执行、失败、批准排除与通过分列。在分项计划内提交可复建的验证摘要和复审结论，按仓推送，给汇总方回传提交号。原始日志、截图和构建产物留在本机材料区。1401 在 T-04～06 汇总四线、V-09 和 H4，交 1420。M3 按 OS-106 → OS-107 → OS-108 →（1418 与 OS-109 并行）→ 1419 推进。来源计划已归档不抵扣目标验收。

## 1. 统计口径

| 范围 | 主项 | 来源已归档 | 未完成 | Spark | Win | 执行中 | 草案 |
|---|---:|---:|---:|---:|---:|---:|---:|
| M3 | 50 | 36 | 14 | 7 | 7 | 6 | 8 |
| M3.5 | 45 | 38 | 7 | 1 | 6 | 6 | 1 |
| 支撑案 1413 | — | — | 1 | 1 | 0 | 1 | 0 |
| **合计** | **95** | **74** | **22** | **9** | **13** | **13** | **9** |

1410、Term-030、UI-286 已归档，后两项的 x86-64 验收仍在下表。1413 已合入，按 r2 重新核本机证据和复审。OS-105 的产品分批按 S5b 计一次。UI-261 在 T-05，已完成四步。C08～10 未选入。独立 WinGet 计划 Man-008（执行中 2/7）只接 D05-W 的既有范围，单列在主线外。若纳入这项外部协作，共 23 份，Win 14 份。

| 执行者 | 环境 | 责任 |
|---|---|---|
| Spark | Linux/ARM64 | 原生实现、服务和数据、真窗、错误恢复、局部回归、独立复审和归档 |
| Spark | Aunix/ARM64，KVM/QEMU | OS-105 集中核适用应用，OS-103 提供已验证的来宾基准。记录软件渲染、补库等限制 |
| Win | Windows/x86-64 | W1、W2、W3a 集中实测，W4 核对，J01/J03、S5d 按各自范围签收 |
| Win | Aunix/x86-64，VMware | UI-261 和 OS-102 现场，OS-106～109 的打包、安装与恢复，J01 的语言目标检查 |

按实际运行系统和架构认定结果。跨编译和制备只记产物。Linux/X11、嵌套 Weston、Aunix 来宾分别登记。ARM64 来宾结果不覆盖 x86-64 发行门槛。对端尚未实跑或回签，不影响来源计划完成本机复审与归档。

<a id="spark"></a>

## 2. Spark · 7 份执行中，2 份草案

| 顺序 | 计划 | 当前进度 | 下一步与并行条件 |
|---|---|---|---|
| 1 | [PLAN-1413 · 后端](../../plans/archive/1413-m35-spark-a2r-app-backend-stdlib.md) | 执行中 3/6 | 复核真实生成工程和两款调用。处理 Node 依赖、空 stderr 和 HTTP 截止首败，再独立复审。Windows/MSVC 交 W1/W2。 |
| 1 | [Man-009 · B07](../../../../auto-man/docs/plans/009-m3-public-av-a2r-rq.md) | 执行中 3/6 | 先交最小入口样本。核本机键鼠缺口、18/19 首败、R-06 和阶段合入差额，交 P-02/03 后独立复审。 |
| 1 | [Notes-010 · C03](../../../../auto-notes/docs/plans/010-m3-notes-installed-recovery.md) | 执行中 3/6 | 真窗 4/4 已记。T-04 核中文、附件和恢复证据及端点回收。镜像输入交 D04。 |
| 1 | [Explorer-009 · C04](../../../../auto-explorer/docs/plans/archive/009-m3-explorer-a2r-file-flows.md) | 已归档 6/6 | 已合入 auto-explorer 主线 `5b3b51d`（Linux/ARM64 开发包）。五种失败如实拒绝，真实服务下载与 RQ 新建文件夹经真实输入验过；见其 `docs/reports/plan-009.md`。 |
| 1 | [Launcher-005 · C06](../../../../auto-launcher/docs/plans/005-m3-launcher-activation-and-refresh.md) | 执行中 3/6 | T-04 待真实卸载刷新、A2R 回执和桌面失败路径。已验 AV 回执依赖本地 auto-ui 专树。 |
| 1 | [Man-007 · D05](../../../../auto-man/docs/plans/007-install-app-and-featurepack.md) | 执行中 0/9 | 接已归档 006、062、088，核原生双入口与真实任务接口。和 Man-009 的共享 CLI 及清单改动串行合入。 |
| 1 | [Term-031 · C05](../../../../auto-term/docs/plans/031-m3-terminal-installed-shell.md) | 草案 0/6 | 可开工。接 Term-030 的核心库，直接传 cwd 测文件、尺寸、中断、退出 37 和回收。无需等待 C04/C06。 |
| 1 | [Config-018 · C07](../../../../auto-os-config/docs/plans/018-m3-settings-persistence-and-pty.md) | 草案 0/6 | 可与 C05 并行。核真实 autoos 服务、双根恢复和终端库加载，避免同时改共享桥接。 |
| 1→2 | [OS-105 · S5b](../../../../auto-os/docs/plans/105-m35-spark-apps-acceptance.md) | 执行中 1/6 | 立即收阶段件，按版本复算 20 格。Spark 集中安排 ARM64 来宾。保留 calendar 失败、缺源和专项。其余 23 款行为仍按原授权边界处理。 |

<a id="windows"></a>

## 3. Win · 本机与联合签收 7 份

| 顺序 | 计划 | 当前进度 | 下一步与并行条件 |
|---|---|---|---|
| 1→2 | [1401 · W4](../../plans/1401-m35-windows-milestone-signoff.md) | 执行中 2/8 | 先做 T-03 候选与差额分发，保持原 271 键，增量单列。四线同版和 H4 到齐后签 W4。 |
| 1 | [1399 · W1](../../plans/archive/1399-m35-windows-language-aac-acceptance.md) | 已归档 8/8 | `@3d0aafb620` 47/47 PASS + `1413-W` PASS，已交 1401 `delta12`。 |
| 1 | [1400 · W2](../../plans/archive/1400-m35-windows-native-abi-acceptance.md) | 已归档 9/9 | `@3d0aafb620` 47 PASS + 1 N/A，`D-1400-08/09/10` 全闭，`cargo t all` 35/35 PASS，已交 1401 `delta12`。 |
| 1 | [UI-278 · W3a](../../../../auto-ui/docs/plans/278-m35-windows-ui-desktop-acceptance.md) | 执行中 1/9 | T-02/05 可并行准备。按独占场次核 Windows A/B/A、双 DPI、双实例、CLI、FFI、媒体和应用。 |
| 5 | [1418 · J01](../../plans/1418-m3-language-candidate-acceptance.md) | 草案 0/8 | 接 OS-108、A09、B10。Windows 与 Aunix x86-64 核语言、标准库、三端和历史差异，和 J02 并行。 |
| 6 | [1419 · J03](../../plans/1419-m3-joint-milestone-signoff.md) | 草案 0/7 | J01 与 J02 交齐同版结论后核批量回归与差额，签 M3。 |
| 独立终签 | [1420 · S5d](../../plans/1420-m35-joint-milestone-signoff.md) | 草案 0/8 | 接 W4 与 S5b、S5c、D7、L1/L2。核四种环境的版本、拒绝、恢复与范围后签 M3.5。无需等待 J03。 |

<a id="aunix"></a>

## 4. Win · Aunix/x86-64 现场 6 份

| 顺序 | 计划 | 当前进度 | 下一步与并行条件 |
|---|---|---|---|
| 1 | [UI-261 · B06](../../../../auto-ui/docs/plans/261-m3-desktop-input-and-file-services.md) | 执行中 4/7 | T-05 需真实 COSMIC 登录。核 IME、剪贴板、拖放、文件选择与取消、指针命中。 |
| 1 | [OS-102 · W3b](../../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md) | 执行中 1/11 | 接 H3 核最小包、菜单、换代、恢复与 V-09，分批收产品。H4 在 D04 之前，不能反等集成镜像。 |
| 2 | [OS-106 · D04](../../../../auto-os/docs/plans/106-m3-first-integrated-image.md) | 草案 0/6 | 可先预审。接 B07、Counter、Notes 阶段件。采用 Spark 桌面包先核 H4，空盘安装后交 OS-107。 |
| 3 | [OS-107 · C02](../../../../auto-os/docs/plans/107-m3-counter-installed-matrix.md) | 草案 0/6 | 在 D04 安装机核 Counter 与 Notes 各四格。接 B06 的实际输入证据。 |
| 4 | [OS-108 · D06](../../../../auto-os/docs/plans/108-m3-release-candidate-freeze.md) | 草案 0/6 | 接八格、D02～05、B06～09、A09 与入选产品。在待冻版本先验应用联动、Nix 和设备，再冻结 ISO、应用、锁和恢复清单。 |
| 5 | [OS-109 · J02](../../../../auto-os/docs/plans/109-m3-installed-system-acceptance.md) | 草案 0/6 | 接 D06 后空盘重装，核断介质启动、11 个安装恢复键与所有业务键。和 J01 并行。 |

## 5. 并行实施与交接

- **Spark**　开发、离线核验与台账复算可同时推进。已有专树的计划由原会话续做。交互窗口按 Notes → Explorer → Launcher → AutoTerm → Config 预约，Man 两案按就绪时间插入，独占焦点时单例运行。OS-105 先复用同版结果，来宾切换、重构建和真窗错峰。
- **Win**　1401 先发版本，1399、1400、UI-278、OS-102 分线准备，UI-261 可单独预约。Windows 原生、VMware 真窗和重启错峰。W4 只等本期分项，M3.5 终签再等 Spark 汇总。
- **M3**　OS-106 → OS-107 → OS-108 →（1418 ∥ OS-109）→ 1419。安装态串联的两条路径是 Launcher → Explorer → 指定目录终端，以及用户级软件安装、更新、卸载和恢复。候选冻结前先实跑，再用冻结介质做系统回归。

<a id="handoff"></a>

### 分平台交接表

键后缀 W 指 Windows/x86-64，A 指 Aunix/x86-64，K 指 Aunix/ARM64 来宾。各项均待接收侧按版本核验，已有记录按实际覆盖复用。接收人按各自计划中指定的阶段执行，整行仅记录一次原始结果。

| 键 | 来源 | 接收计划 | 需保留的验收内容 |
|---|---|---|---|
| 1413-W | [PLAN-1413 · 后端](../../plans/archive/1413-m35-spark-a2r-app-backend-stdlib.md) | [1399 · W1](../../plans/archive/1399-m35-windows-language-aac-acceptance.md)、[1400 · W2](../../plans/archive/1400-m35-windows-native-abi-acceptance.md) | 在 Windows/MSVC 按 1413 V-04 复跑四组及受影响增量，逐例核 66 个 MSVC、/STACK:268435456、32 个 Node 依赖、worker 空 stderr 与 HTTP 截止。W1 主测，W2 核工具、链接和 ABI 差异，保留首败与重放。（`@3d0aafb620` 已通过。） |
| B07-W | [Man-009 · B07](../../../../auto-man/docs/plans/009-m3-public-av-a2r-rq.md) | [UI-278 · W3a](../../../../auto-ui/docs/plans/278-m35-windows-ui-desktop-acceptance.md) | P-03 的 Windows 公开参数、默认执行器、独立窗与 RQ、双实例和非法组合拒绝。记录实际进程与宿主退出。 |
| B07-A | [Man-009 · B07](../../../../auto-man/docs/plans/009-m3-public-av-a2r-rq.md) | [OS-102 · W3b](../../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md)、[OS-106 · D04](../../../../auto-os/docs/plans/106-m3-first-integrated-image.md)、[OS-107 · C02](../../../../auto-os/docs/plans/107-m3-counter-installed-matrix.md) | P-02/P-03 的 x86-64 正路径。OS-102 先按 H3 最小包核 AV 工程与 A2R 安装包各两窗。OS-106 核包、菜单与发行记录，OS-107 在安装机复测 Counter 计数、双实例、断连和重开。 |
| D05-W | [Man-007 · D05](../../../../auto-man/docs/plans/007-install-app-and-featurepack.md) | [Man-008 · WinGet](../../../../auto-man/docs/plans/008-install-windows-winget.md)、[UI-278 · W3a](../../../../auto-ui/docs/plans/278-m35-windows-ui-desktop-acceptance.md) | Man-008 用 WinGet 核独立与嵌入入口、身份拒绝、同一任务、关闭重开、失败与恢复。UI-278 核 Windows 宿主与焦点，另列 WinGet 外部结果。 |
| D05-A | [Man-007 · D05](../../../../auto-man/docs/plans/007-install-app-and-featurepack.md) | [OS-108 · D06](../../../../auto-os/docs/plans/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/109-m3-installed-system-acceptance.md) | V-04/05/07/08 在无源码和 SDK 的 COSMIC 普通账户验 Nix 包、菜单与命令同入口、热键不变、真实用户 profile 安装更新卸载、预装只读、同一任务、崩溃重登、重试和旧代数据保护。 |
| C03-A | [Notes-010 · C03](../../../../auto-notes/docs/plans/010-m3-notes-installed-recovery.md) | [UI-261 · B06](../../../../auto-ui/docs/plans/261-m3-desktop-input-and-file-services.md)、[OS-106 · D04](../../../../auto-os/docs/plans/106-m3-first-integrated-image.md)、[OS-107 · C02](../../../../auto-os/docs/plans/107-m3-counter-installed-matrix.md)、[OS-109 · J02](../../../../auto-os/docs/plans/109-m3-installed-system-acceptance.md) | UI-261 核输入与文件服务，OS-106 装 Notes 并核服务、数据根和库。OS-107 核四格中文预编辑、取消、保存、搜索、附件、冲突拒写与重启恢复，连同 Counter 交八格。OS-109 核同版回归。 |
| C04-A | [Explorer-009 · C04](../../../../auto-explorer/docs/plans/archive/009-m3-explorer-a2r-file-flows.md) | [OS-108 · D06](../../../../auto-os/docs/plans/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/109-m3-installed-system-acceptance.md) | Explorer 菜单、文件关联、中文目录、205 项逐个比对、冲突取消、权限与链接保护、受控下载与缺服务、重开和指定目录移交。 |
| C05-A | [Term-031 · C05](../../../../auto-term/docs/plans/031-m3-terminal-installed-shell.md) | [OS-108 · D06](../../../../auto-os/docs/plans/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/109-m3-installed-system-acceptance.md) | Launcher → Explorer → AutoTerm 经真实关联传中文和空格目录，核 pwd、stty、写入 proof.txt 及 Explorer 读回，核中断、退出 37、缺库、重开和进程回收。 |
| C06-A | [Launcher-005 · C06](../../../../auto-launcher/docs/plans/005-m3-launcher-activation-and-refresh.md) | [OS-108 · D06](../../../../auto-os/docs/plans/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/109-m3-installed-system-acceptance.md) | 安装目录增删刷新、启动与二次聚焦、空目录与冲突 ID、迟到回执、拒绝不入历史、双用户重登和卸载失效。与 C05-A 共享联动场景并分列判据。 |
| C07-A | [Config-018 · C07](../../../../auto-os-config/docs/plans/018-m3-settings-persistence-and-pty.md) | [OS-108 · D06](../../../../auto-os/docs/plans/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/109-m3-installed-system-acceptance.md) | 真实配置服务、双根和多 Store 隔离、备份与主写故障、断服、系统生效与重启持久化，验终端尺寸、缺库、关闭和重建。 |
| B08-W | [Term-030 · B08](../../../../auto-term/docs/plans/archived/030-m3-shared-linux-pty.md) | [UI-278 · W3a](../../../../auto-ui/docs/plans/278-m35-windows-ui-desktop-acceptance.md) | Windows 同版 autoterm_core.dll 实跑 engine_ffi_integration.rs 的 4 个 cfg(windows) 用例，核 cmd、timeout 和清退。 |
| B08-A | [Term-030 · B08](../../../../auto-term/docs/plans/archived/030-m3-shared-linux-pty.md) | [OS-102 · W3b](../../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md)、[OS-108 · D06](../../../../auto-os/docs/plans/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/109-m3-installed-system-acceptance.md) | 同版 x86-64 libautoterm_core.so 核加载路径、哈希与 22 个导出，跑 linux_pty、pty_lifecycle、autoterm-engine-ffi-tests，AutoTerm 与 Config 实开 PTY、交互、断连、缺库拒绝、回收，父进程核 exit 37。 |
| B09-W | [UI-286 · B09](../../../../auto-ui/docs/plans/archive/286-m3-graphics-media-devices.md) | [UI-278 · W3a](../../../../auto-ui/docs/plans/278-m35-windows-ui-desktop-acceptance.md) | Windows 用 ace-bridge 实跑 plan116_av_package_media 六例，验设备、缩放与媒体，核真实渲染后端、解码、首帧、暂停、重开和释放。 |
| B09-A | [UI-286 · B09](../../../../auto-ui/docs/plans/archive/286-m3-graphics-media-devices.md) | [UI-261 · B06](../../../../auto-ui/docs/plans/261-m3-desktop-input-and-file-services.md)、[OS-102 · W3b](../../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md)、[OS-108 · D06](../../../../auto-os/docs/plans/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/109-m3-installed-system-acceptance.md) | UI-261 核 COSMIC 两档缩放下的真实指针命中与焦点，OS-102 核 Wayland 独立窗及 RQ 的设备与软件回退标识、缩放输入、视频和音频设备、libmpv 实际装载、暂停恢复与退出。缺设备须列明。 |
| S5b-W | [OS-105 · S5b](../../../../auto-os/docs/plans/105-m35-spark-apps-acceptance.md) | [UI-278 · W3a](../../../../auto-ui/docs/plans/278-m35-windows-ui-desktop-acceptance.md) | 按 OS-105 的 29 入口、28 产品及采用差异，逐批核 Windows 适用入口、交互、错误与恢复。两条 Jade 分列。 |
| S5b-A | [OS-105 · S5b](../../../../auto-os/docs/plans/105-m35-spark-apps-acceptance.md) | [OS-102 · W3b](../../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md) | 按同一清单验证 Aunix x86-64 应用、包、菜单、服务、交互、失败与恢复。首发五款与后续 23 款分批，逐项说明平台适用性。 |
| S5b-K | [OS-105 · S5b](../../../../auto-os/docs/plans/105-m35-spark-apps-acceptance.md) | [OS-105 · S5b](../../../../auto-os/docs/plans/105-m35-spark-apps-acceptance.md) | Spark 统一在 KVM/QEMU 的 Aunix ARM64 来宾对照 OS-103，核镜像、内核、包架构、Wayland、真实窗口与服务、退出和恢复。按实际支持范围分批复用同版证据，列出 x86-64 专属入口及依据。 |

来源案随 Git 提交可复建的 §9 或报告摘要，包含仓库和提交、依赖与工具、包身份、命令、场景、正反预期、实测及未验原因。接收方按键、环境、版本、窗口和场景追加实测。错误与未执行分列，变更后补验受影响项。真实失败须有责任人、复现和关闭条件，阻断相应验收与终签。归档来源不自动关闭下游结果，也不重开已归档来源。

## 6. 本批 Git 交接基线

以下是本次 Win 端可获取的主线输入。auto-lang 以包含本文第 3 版的提交为准，可用 `git log -1 --format=%H -- docs/design/strategy/v06-m3-m35-execution.md` 核对本地版本。表中为短 SHA，验收时记录完整 SHA。正式采用组合由 1401 或 OS-108 分别确认。

| 独立仓 | 分支 | 本批输入 | AutoOS 当前 gitlink |
|---|---|---|---|
| auto-lang | master | 本文所在提交，前一版 `4dd68d78cf` | — |
| auto-ui | master | `b77bc55c58` | — |
| auto-man | master | `e70dca7f64` | — |
| auto-os | main | `e0fbedc963` | — |
| auto-notes | main | `56d8e67df2` | `78d2b4a77a` |
| auto-explorer | main | `dd6b5d7789` | `47d26b49eb` |
| auto-launcher | main | `644a21f4d9` | `7d20c1e886` |
| auto-term | main | `893c1064db` | `a6a554bbc1` |
| auto-os-config | main | `721e3f41dd` | `1afc7198ae` |

**尚未落主的输入**　OS-105 的台账和脚本在 auto-os 的 `codex/os-105`（`b74c4cf2d2`），主线已有进度摘要。Explorer-009 已合入 auto-explorer 主线（`5b3b51d`）。Launcher-005 使用的 auto-ui 宿主改动 `a66a245c` 按原授权仅在本地分支，当前主线无法重现该组合。先登记受影响的格位，等对应版本交付后再验。Notes-010 已交 Spark 真窗 4/4，安装机验证仍由 OS-107 接收。
