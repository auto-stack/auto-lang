# M3 与 M3.5 未完成计划和执行顺序

2026-12-21 · 第 4 版 · [Win 接手入口](#win-start) · [M3](v06-m3-delivery-roadmap.md#windows-allocation) · [M3.5](v06-m35-delivery-roadmap.md#dispatch) · [Spark](#spark) · [Windows](#windows) · [Aunix x86-64](#aunix) · [交接表](#handoff)

**10 份未完成，全部在 Win/Aunix；Spark 0 份（`OS-105` 已归档 6/6）。** Spark 端 **M3 全部 7 份计划、支撑案 `PLAN-1413` 及 `OS-105` 均已独立复审并归档**（`Man-009`、`Man-007`、`Notes-010`、`Explorer-009`、`Launcher-005`、`Term-031`、`Config-018`、`1413`、`OS-105`）；Win 端 **`1399`（W1）、`1400`（W2）、`UI-278`（W3a）已归档**，**`1401`（W4）12/12 外部阻断已清零**。下表列执行顺序，不启动新会话或授权发布。

<a id="win-start"></a>

## Win 端接手入口

**先读本文 §3、§4 和 §5 的[分平台交接表](#handoff)，再从 [1401 · W4](../../plans/1401-m35-windows-milestone-signoff.md) r4 收口剩余验收回执。** 具体输入、测试命令、反例和验收标准见各接收计划的 §5～8，已验范围与首败见 §9。UI-261 使用 §4～6。旧记录与修订冲突时使用最新修订。

1. **同步和选版**　在 Win 主机按 §6 核九个独立仓的默认分支、上游与本地改动。对干净主检出逐仓执行 `git pull --rebase`，保留在途工作树。记录本机实际采用的完整 SHA、锁、工具与产物摘要。对照 AutoOS 的 `git ls-tree -r HEAD -- apps`，将独立产品版本和组合版本分列。
2. **核清验证范围**　1401 §9 增量 14 已记录 12/12 外部阻断清零（`missing-deliverables.json` 为 `[]`），当前总账 94 通过 / 1 已批准不适用 / 0 失败 / 179 待验。W1（[1399](../../plans/archive/1399-m35-windows-language-aac-acceptance.md)）、W2（[1400](../../plans/archive/1400-m35-windows-native-abi-acceptance.md)）、W3a（[UI-278](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md)）已归档，待正式入账 W3a 59 键、W3b 120 键及 Aunix H4 回执。
3. **分派与去重**　按来源、提交、目标、场景和检查名映射 §5。17 个移交键中，6 个 W 和 10 个 A 由 Win 端按阶段接收，S5b-K 留在 Spark。M3 安装项走 §4，独立 WinGet 业务见 [Man-008](../../../../auto-man/docs/plans/008-install-windows-winget.md)。
4. **当前可执行项**　Win 端继续 [OS-102 · W3b](../../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md)（已达 30/120 键通过、B08-A r2 通过）与 [UI-261 · M3 B06](../../../../auto-ui/docs/plans/261-m3-desktop-input-and-file-services.md)（live Wayland 自动化 4/4+4/4 通过，待解锁 COSMIC 物理交互），随后推进 M3 安装态 OS-106 → OS-107 → OS-108 →（1418 ∥ OS-109）→ 1419，以及 M3.5 终签 1420。

| 当前接收方 | 先做哪步 | 本轮重点 |
|---|---|---|
| [1401 · W4](../../plans/1401-m35-windows-milestone-signoff.md) r4 | T-04～06 | 12/12 外部阻断已清零；入账 W3a（UI-278 已归档）、W3b（OS-102）与 H4 回执后签 W4，交 1420 |
| [OS-102 · W3b](../../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md) r3 | T-02、T-05/06/07 | B08-A r2 已通、V-09 1040/1041/1398/1403/1405 已通；收尾 B09-A（`libmpv` 已装）、H4 终签与 90 项待验键 |
| [UI-261 · M3 B06](../../../../auto-ui/docs/plans/261-m3-desktop-input-and-file-services.md) r3 | T-05 | live Wayland 自动化 4/4+4/4 已通；待解锁 COSMIC 控制台实测 IME、剪贴板、拖放、文件对话框与双档缩放指针命中 |

**结果回传**　每条检查保留 `key,owner,candidate,status,evidence`，另记系统与架构、执行命令、退出码、实际分母、首败、修复和复验。未执行、失败、批准排除与通过分列。来源计划已归档不抵扣目标验收。

## 1. 统计口径

| 范围 | 主项 | 来源已归档 | 未完成 | Spark | Win | 执行中 | 草案 |
|---|---:|---:|---:|---:|---:|---:|---:|
| M3 | 50 | 43 | 7 | 0 | 7 | 1 | 6 |
| M3.5 | 45 | 42 | 3 | 0 | 3 | 2 | 1 |
| 支撑案 1413 | — | （1 已归档） | 0 | 0 | 0 | 0 | 0 |
| **合计** | **95** | **85** | **10** | **0** | **10** | **3** | **7** |

已归档：Spark 端 `PLAN-1413`、`Man-009`、`Man-007`、`Notes-010`、`Explorer-009`、`Launcher-005`、`Term-031`、`Config-018`、`OS-105`（加此前 `1410`、`Term-030`、`UI-286`）；Win 端 `1399`（W1）、`1400`（W2）、`UI-278`（W3a，含 T-11）。独立 WinGet 计划 Man-008（执行中 2/7）单列在主线外；若纳入，共 12 份，Win 11 份。

| 执行者 | 环境 | 责任 |
|---|---|---|
| Spark | Linux/ARM64 | **M3 全部、1413 及 OS-105 已归档** |
| Spark | Aunix/ARM64，KVM/QEMU | `OS-105` 已归档（§4.1 登记 `OS-103` 基准与 `S5b-K` 适用项；多应用 ARM64 来宾按 A1 裁定保留 deferred/blocked） |
| Win | Windows/x86-64 | W1/W2/W3a 已归档；W4 收口，J01/J03、S5d 签收 |
| Win | Aunix/x86-64，VMware | `UI-261` 和 `OS-102` 现场，`OS-106～109` 打包、安装与恢复，J01 语言目标检查 |

按实际运行系统和架构认定结果。ARM64 来宾结果不覆盖 x86-64 发行门槛。对端尚未实跑或回签，不影响来源计划完成本机复审与归档。

<a id="spark"></a>

## 2. Spark · 0 份执行中（9 份已归档）

| 顺序 | 计划 | 当前进度 | 下一步与说明 |
|---|---|---|---|
| — | [PLAN-1413 · 后端](../../plans/archive/1413-m35-spark-a2r-app-backend-stdlib.md) | **已归档 6/6** | r2 复审 `pass`（`4808da08d`/`5823459ee`）；TS/`tsready` **88/88 PASS**（清除 r1 `tsready_02` 注记），`1413-W` 已由 W1/W2 关闭。 |
| — | [Man-009 · B07](../../../../auto-man/docs/plans/archived/009-m3-public-av-a2r-rq.md) | **已归档 6/6** | 已合入 `auto-man@cfacb38`；`p009` 4/4、双实例 `av-rq` 与 R-06 通过；`B07-W/A` 交 `UI-278`/`OS-102/106/107`。 |
| — | [Notes-010 · C03](../../../../auto-notes/docs/plans/archived/010-m3-notes-installed-recovery.md) | **已归档 6/6** | 复审 `pass`（`c848842`/`380ee25`）；Spark 四格真窗 + 无头 10/10 通过（含截图精述注记）；`C03-A`/`D04` 交 `UI-261`/`OS-106/107/109`。 |
| — | [Explorer-009 · C04](../../../../auto-explorer/docs/plans/archive/009-m3-explorer-a2r-file-flows.md) | **已归档 6/6** | 已合入 `auto-explorer@b88dcdd`；14 项文件操作 + 205 项 + 真实下载服务 + RQ 新建文件夹通过；`C04-A` 交 `OS-108/109`。 |
| — | [Launcher-005 · C06](../../../../auto-launcher/docs/plans/archive/005-m3-launcher-activation-and-refresh.md) | **已归档 6/6** | 复审 `pass`（`a75bb87`）；基于已合入 `auto-ui@3d8df5e4`/`d613af87` 与 `auto-os@09a90ca` 完成 `r16-landed`：真实 `ui-desktop` `ok`→`focus` + XDG 存储/重读/双用户隔离、`ace` 13/13、四格真窗通过；`C06-A` 交 `OS-108/109`。 |
| — | [Man-007 · D05](../../../../auto-man/docs/plans/archived/007-install-app-and-featurepack.md) | **已归档 9/9** | 已合入 `auto-man@b55f782`；`auto-man-install-ui` + `V-01..08` 42/42 + AV 冒烟通过；`D05-W/A` 交 `Man-008`/`UI-278`/`OS-108/109`。 |
| — | [Term-031 · C05](../../../../auto-term/docs/plans/archived/031-m3-terminal-installed-shell.md) | **已归档 6/6** | 已合入 `auto-term@6d964c2`（并合并 Win `B08-W` `053feba` 及默认 shell 修复 `485e7fa`）；V-01..04、`linux_pty` 7/7、exit 37 通过；`C05-A` 交 `OS-108/109`。 |
| — | [Config-018 · C07](../../../../auto-os-config/docs/plans/archive/018-m3-settings-persistence-and-pty.md) | **已归档 6/6** | 已合入 `auto-os-config@d5523a6`；`Xvfb :23` 五模式 + V-04 PTY 通过（0 panic）；`C07-A` 交 `OS-108/109`。 |
| — | [OS-105 · S5b](../../../../auto-os/docs/plans/archive/105-m35-spark-apps-acceptance.md) | **已归档 6/6** | 复审 Round 2 `pass`（`134224b`）；已收编五款首发并完成全部 21 个已检出后续入口四批次 `ace_acceptance.py` 实跑；台账 146 行/113 格：**已验 48 / 失败 6 / 阻塞 1 / 未验 91**（`source_deltas: ['auto-term']`，r6 已复验 `485e7fa` core/PTY/`$SHELL`/AV）；6 失败 + 1 阻塞及 10 款子集/`skipped` 具名回交责任仓，缺仓 `auto-musk`/`jade-edit`、原生 `auto-scape` 与 `S5b-K` 多应用来宾按 A1 裁定保留范围外/延期。 |

<a id="windows"></a>

## 3. Win · 本机与联合签收 3 份未完成（3 份已归档）

| 顺序 | 计划 | 当前进度 | 下一步与并行条件 |
|---|---|---|---|
| — | [1399 · W1](../../plans/archive/1399-m35-windows-language-aac-acceptance.md) | **已归档 8/8** | `@3d0aafb620` 47/47 通过（含 `1413-W` 通过）。 |
| — | [1400 · W2](../../plans/archive/1400-m35-windows-native-abi-acceptance.md) | **已归档 9/9** | `@3d0aafb620` 47 通过 / 1 已批准不适用 / 0 失败（`D-1400-08/09/10` 闭环）。 |
| — | [UI-278 · W3a](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md) | **已归档 10/10 + T-11** | `@d613af87` 完成 T-08 豁免、`DEBT-022/023` 关闭及 T-11 桌面外壳修复（新登 `DEBT-024/025`）。 |
| 1 | [1401 · W4](../../plans/1401-m35-windows-milestone-signoff.md) | 执行中 2/8 | 增量 14 **12/12 外部阻断清零**（94 通过 / 1 不适用 / 0 失败 / 179 待验）；收齐 W3a/W3b/H4 入账后签 W4。 |
| 5 | [1418 · J01](../../plans/1418-m3-language-candidate-acceptance.md) | 草案 0/8 | 接 OS-108、A09、B10。Windows 与 Aunix x86-64 核语言、标准库、三端和历史差异，和 J02 并行。 |
| 6 | [1419 · J03](../../plans/1419-m3-joint-milestone-signoff.md) | 草案 0/7 | J01 与 J02 交齐同版结论后核批量回归与差额，签 M3。 |
| 独立终签 | [1420 · S5d](../../plans/1420-m35-joint-milestone-signoff.md) | 草案 0/8 | 接 W4 与 S5b、S5c、D7、L1/L2。核四种环境的版本、拒绝、恢复与范围后签 M3.5。无需等待 J03。 |

<a id="aunix"></a>

## 4. Win · Aunix/x86-64 现场 6 份

| 顺序 | 计划 | 当前进度 | 下一步与并行条件 |
|---|---|---|---|
| 1 | [UI-261 · B06](../../../../auto-ui/docs/plans/261-m3-desktop-input-and-file-services.md) | 执行中 4/7 | live `wayland-1` 自动化 4/4+4/4 已通；待解锁 COSMIC 控制台验 IME、剪贴板、拖放、文件选择与双档缩放指针命中。 |
| 1 | [OS-102 · W3b](../../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md) | 执行中 1/11 | `B08-A` r2 已通、V-09 1040/1041/1398/1403/1405 已通、`libmpv` 已装；W3b 键草案 30 通过 / 90 受阻，待收尾 B09-A 与 H4 终签。 |
| 2 | [OS-106 · D04](../../../../auto-os/docs/plans/106-m3-first-integrated-image.md) | 草案 0/6 | 接已归档 B07、Notes-010 与 Counter 阶段件。采用桌面包核 H4，空盘安装后交 OS-107。 |
| 3 | [OS-107 · C02](../../../../auto-os/docs/plans/107-m3-counter-installed-matrix.md) | 草案 0/6 | 在 D04 安装机核 Counter 与 Notes 各四格，接 B06 的实际输入证据。 |
| 4 | [OS-108 · D06](../../../../auto-os/docs/plans/108-m3-release-candidate-freeze.md) | 草案 0/6 | 接八格、D02～05、B06～09、A09 与入选产品（全部 Spark 来源已归档），在待冻版本验联动后冻结 ISO。 |
| 5 | [OS-109 · J02](../../../../auto-os/docs/plans/109-m3-installed-system-acceptance.md) | 草案 0/6 | 接 D06 后空盘重装，核断介质启动、11 个安装恢复键与所有业务键。和 J01 并行。 |

## 5. 并行实施与交接

- **Spark**　M3 全部、1413 及 OS-105 已收口归档；OS-105 的 6 失败 / 1 阻塞与 10 款子集/`skipped` 应用已具名回交责任仓，缺仓 `auto-musk`/`jade-edit`、原生 `auto-scape` 与 `S5b-K` 多应用来宾按 A1 裁定保留范围外/延期。
- **Win**　`1401` 外部阻断已清零；`OS-102`、`UI-261` 收口现场验证后按 OS-106 → OS-107 → OS-108 →（1418 ∥ OS-109）→ 1419 与 1420 推进。

<a id="handoff"></a>

### 分平台交接表

键后缀 W 指 Windows/x86-64，A 指 Aunix/x86-64，K 指 Aunix/ARM64 来宾。

| 键 | 来源 | 接收计划 | 需保留的验收内容 |
|---|---|---|---|
| 1413-W | [PLAN-1413 · 后端](../../plans/archive/1413-m35-spark-a2r-app-backend-stdlib.md) | [1399 · W1](../../plans/archive/1399-m35-windows-language-aac-acceptance.md)、[1400 · W2](../../plans/archive/1400-m35-windows-native-abi-acceptance.md) | **Windows 已闭环归档**（`1043/1043 PASS`，66/66 MSVC、82+6 TS/`tsready`、`plan727`）。 |
| B07-W | [Man-009 · B07](../../../../auto-man/docs/plans/archived/009-m3-public-av-a2r-rq.md) | [UI-278 · W3a](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md) | P-03 的 Windows 公开参数、默认执行器、独立窗与 RQ、双实例和非法组合拒绝。 |
| B07-A | [Man-009 · B07](../../../../auto-man/docs/plans/archived/009-m3-public-av-a2r-rq.md) | [OS-102 · W3b](../../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md)、[OS-106 · D04](../../../../auto-os/docs/plans/106-m3-first-integrated-image.md)、[OS-107 · C02](../../../../auto-os/docs/plans/107-m3-counter-installed-matrix.md) | P-02/P-03 的 x86-64 正路径、包、菜单与安装机双实例/断连重开。 |
| D05-W | [Man-007 · D05](../../../../auto-man/docs/plans/archived/007-install-app-and-featurepack.md) | [Man-008 · WinGet](../../../../auto-man/docs/plans/008-install-windows-winget.md)、[UI-278 · W3a](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md) | `UI-278` 已验 `19/19 + 8/8`；WinGet 业务由 `Man-008` 续验。 |
| D05-A | [Man-007 · D05](../../../../auto-man/docs/plans/archived/007-install-app-and-featurepack.md) | [OS-108 · D06](../../../../auto-os/docs/plans/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/109-m3-installed-system-acceptance.md) | V-04/05/07/08 无源码/SDK COSMIC 普通账户安装、更新、卸载与旧代数据保护。 |
| C03-A | [Notes-010 · C03](../../../../auto-notes/docs/plans/archived/010-m3-notes-installed-recovery.md) | [UI-261 · B06](../../../../auto-ui/docs/plans/261-m3-desktop-input-and-file-services.md)、[OS-106 · D04](../../../../auto-os/docs/plans/106-m3-first-integrated-image.md)、[OS-107 · C02](../../../../auto-os/docs/plans/107-m3-counter-installed-matrix.md)、[OS-109 · J02](../../../../auto-os/docs/plans/109-m3-installed-system-acceptance.md) | Notes 四格安装态与物理输入/文件服务验证；Spark 候选 `auto-notes@380ee25`（`src` `afcf38d5`）。 |
| C04-A | [Explorer-009 · C04](../../../../auto-explorer/docs/plans/archive/009-m3-explorer-a2r-file-flows.md) | [OS-108 · D06](../../../../auto-os/docs/plans/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/109-m3-installed-system-acceptance.md) | Explorer 菜单、文件关联、中文目录、205 项、冲突取消、权限/链接保护、下载与目录移交。 |
| C05-A | [Term-031 · C05](../../../../auto-term/docs/plans/archived/031-m3-terminal-installed-shell.md) | [OS-108 · D06](../../../../auto-os/docs/plans/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/109-m3-installed-system-acceptance.md) | Launcher → Explorer → AutoTerm 传中文空格目录、`pwd`/`stty`/`proof.txt`/exit 37/回收。 |
| C06-A | [Launcher-005 · C06](../../../../auto-launcher/docs/plans/archive/005-m3-launcher-activation-and-refresh.md) | [OS-108 · D06](../../../../auto-os/docs/plans/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/109-m3-installed-system-acceptance.md) | 安装目录增删卸载刷新、启动与聚焦、回执与双用户重登、跨应用目录参数链。 |
| C07-A | [Config-018 · C07](../../../../auto-os-config/docs/plans/archive/018-m3-settings-persistence-and-pty.md) | [OS-108 · D06](../../../../auto-os/docs/plans/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/109-m3-installed-system-acceptance.md) | 真实配置服务、双根隔离、故障恢复、系统生效重启持久化与终端会话。 |
| B08-W | [Term-030 · B08](../../../../auto-term/docs/plans/archived/030-m3-shared-linux-pty.md) | [UI-278 · W3a](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md) | **已修复通过**（`auto-term@053feba`，`engine_ffi_integration` 7/7）。 |
| B08-A | [Term-030 · B08](../../../../auto-term/docs/plans/archived/030-m3-shared-linux-pty.md) | [OS-102 · W3b](../../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md)、[OS-108 · D06](../../../../auto-os/docs/plans/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/109-m3-installed-system-acceptance.md) | **`OS-102` r2 已通过**（`auto-term@485e7fa` + `auto-ui@dacbe4d7d`，stock e2e、Rust + `exit 37`）。 |
| B09-W | [UI-286 · B09](../../../../auto-ui/docs/plans/archive/286-m3-graphics-media-devices.md) | [UI-278 · W3a](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md) | **已修复通过**（`auto-ui@46ff3192`，`plan116_av_package_media` 6/6，关闭 `DEBT-022`）。 |
| B09-A | [UI-286 · B09](../../../../auto-ui/docs/plans/archive/286-m3-graphics-media-devices.md) | [UI-261 · B06](../../../../auto-ui/docs/plans/261-m3-desktop-input-and-file-services.md)、[OS-102 · W3b](../../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md)、[OS-108 · D06](../../../../auto-os/docs/plans/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/109-m3-installed-system-acceptance.md) | `libmpv` 已装入 Aunix VM；待完成 Wayland 播放、缩放命中与设备标识终签。 |
| S5b-W | [OS-105 · S5b](../../../../auto-os/docs/plans/archive/105-m35-spark-apps-acceptance.md) | [UI-278 · W3a](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md) | 按 OS-105 的 29 入口/28 产品复核 Windows 适用入口与恢复。 |
| S5b-A | [OS-105 · S5b](../../../../auto-os/docs/plans/archive/105-m35-spark-apps-acceptance.md) | [OS-102 · W3b](../../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md) | 按同一清单复核 Aunix x86-64 适用入口与恢复。 |
| S5b-K | [OS-105 · S5b](../../../../auto-os/docs/plans/archive/105-m35-spark-apps-acceptance.md) | [OS-105 · S5b](../../../../auto-os/docs/plans/archive/105-m35-spark-apps-acceptance.md) | 已于 `OS-105` 归档 §4.1 登记 `OS-103` 基准与 x86-64 专属项；多应用 ARM64 来宾按 A1 裁定保留 deferred/blocked。 |

## 6. 本批 Git 基线（Spark 端 2026-12-21）

| 独立仓 | 分支 | 当前 HEAD | 与远端状态 | AutoOS 当前 gitlink |
|---|---|---|---|---|
| auto-lang | master | 本文所在提交（`5823459ee` 之后） | 本地领先 origin（未推送） | — |
| auto-ui | master | `d613af87`（含 `3d8df5e4`） | 已同步 origin | — |
| auto-man | master | `e9602e0`（含 `cfacb38`/`b55f782`） | 已同步 origin | — |
| auto-os | main | `49e460b`（含 `09a90ca`、OS-105 r5～r7 与归档） | 本地领先 origin 4（未推送） | — |
| auto-notes | main | `380ee25`（含 NOTES-010 归档） | 本地领先 origin 4（未推送） | `78d2b4a77a` |
| auto-explorer | main | `b88dcdd`（含 EXPLORER-009 归档） | 已同步 origin | `47d26b49eb` |
| auto-launcher | main | `a75bb87`（含 LAUNCHER-005 归档） | 本地领先 origin 3（未推送） | `7d20c1e886` |
| auto-term | main | `485e7fa`（含 TERM-031/B08-W/shell） | 已同步 origin | `a6a554bbc1` |
| auto-os-config | main | `d5523a6`（含 CONFIG-018 归档） | 已同步 origin | `1afc7198ae` |

**全部原专树状态**：`codex/os-105`（`b139171`）已并入 `auto-os` `main`；`launcher-005`（`auto-ui` `a66a245c` == `3d8df5e4`）专树与分支已守卫清理。
