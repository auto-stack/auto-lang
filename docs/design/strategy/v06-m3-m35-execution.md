# M3 与 M3.5 未完成计划和执行顺序

2026-12-23 · 第 7 版 · [Win 接手入口](#win-start) · [M3](v06-m3-delivery-roadmap.md#windows-allocation) · [M3.5](v06-m35-delivery-roadmap.md#dispatch) · [Spark](#spark) · [Windows](#windows) · [Aunix x86-64](#aunix) · [并行顺序](#sequence) · [交接表](#handoff) · [M8 后](#after-m8)

**主线剩 3 份草案。** Spark 负责 [1445](../../plans/1445-m35-spark-explorer-aac-term-repairs.md) 修复与 [OS-112](../../../../auto-os/docs/plans/112-m35-spark-arm64-joint-revalidation.md) 双环境复验，Win 负责 [1420](../../plans/1420-m35-joint-milestone-signoff.md) 联签。另有 [Config-020](../../../../auto-os-config/docs/plans/020-fresh-user-config-defaults.md) 一份支撑案待 Win 收尾。按未归档文件合计 4 份，Spark 2、Win 2。2026-12-23 本轮只授权规划，未启动实施、测试、发布或环境操作。

<a id="win-start"></a>

## Win 端接手入口

1. **先核版本。** 本轮交接提交在对应仓可取后，核各仓默认分支、未推送提交、子模块与工作区。干净且无人写入时按仓同步。保留其他会话未提交内容。将独立应用、`git ls-tree -r HEAD -- apps` 的组合版本与实测包分列。
2. **保留 M3 签收范围。** [1419](../../plans/archive/1419-m3-joint-milestone-signoff.md) 已有条件联签。按[报告 §1、§8](../../reports/plan-1419.md)保留 `d06-r05`、D04 回退、AV 单轮失败及 OS-109 未验与受阻项。未创建阶段标签或发布正式 `v0.6`。
3. **领取 1420 r4。** 获准后可先建候选并核 17 个交接键的归属。6 个 W、10 个 A 归 Win，S5b-K 由 Spark 在 [OS-112](../../../../auto-os/docs/plans/112-m35-spark-arm64-joint-revalidation.md) 汇总。1420 重点核 1413-W、S5b-W、S5b-A、S5b-K，Linux/ARM64 业务另列。按[并行顺序](#sequence)收取最终差额。
4. **交接回传。** 从各计划 §5～8 取验收合同，在 §9 区分原始记录与复验。保留来源、完整提交、锁、包和加载件摘要、命令、真实用例数、退出码、首败、修复、恢复和未验项。对换版只复用可证明等价的结果。

## 1. 统计口径

| 主线 | 交付单元 | 有归档来源 | 跟踪文件 | 已归档文件 | 开放 | Spark | Win | 执行中 | 草案 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| M3 | 50 | 50 | 50 | 50 | 0 | 0 | 0 | 0 | 0 |
| M3.5 | 45 | 44 | 57 | 54 | 3 | 2 | 1 | 0 | 3 |
| 合计 | 95 | 94 | 107 | 104 | 3 | 2 | 1 | 0 | 3 |

M3 按 [1419 §2](../../reports/plan-1419.md) 的 50 主项逐项计一次。M3.5 按原 50 份文件加已归档的五份 S5b 补案，再加本轮两案。X4 的两份文件合并计一项，S5b 各批仍计一项。1445 的 AAC 工作同时追踪 1419 的批量首败，文件仅在 M3.5 计一次。归档来源数不能用于推算验收通过率。[UI-287](../../../../auto-ui/docs/reports/plan-287.md)、1413、Man-008 等支撑交付单列。

**主线以外的收尾**　[Config-020](../../../../auto-os-config/docs/plans/020-fresh-user-config-defaults.md) 为 `execution_done` 6/6。Win 核对增量复审、019 合入差额及 OS-109 的 `d06-r05` 保存读回记录，按仓规完成交付确认与归档。可与三份草案并行，不重开 1419。主题高亮和系统信息空值仍按原债务处理。

<a id="spark"></a>

## 2. Spark · 两份草案

| 责任仓与计划 | 状态 | 执行范围和交接 |
|---|---|---|
| auto-lang · [1445](../../plans/1445-m35-spark-explorer-aac-term-repairs.md) | drafting 0/8 | Linux/ARM64 定向修复。Explorer AV 文件打开、真实输入与 RQ 稳定性，AAC 1044 路线摘要与 43 项回归，AutoTerm 目录和核心库版本绑定。T-05 给候选，T-07 给交付版本 |
| auto-os · [OS-112](../../../../auto-os/docs/plans/112-m35-spark-arm64-joint-revalidation.md) | drafting 0/8 | Linux/ARM64 真窗和 KVM/QEMU Aunix/ARM64 来宾共用来源清单，各核 20 个组合。分别出业务与恢复结论，交 1420 |

**已归档的输入**　[OS-110](../../../../auto-os/docs/reports/plan-110.md) 窗口层 16/20、Term 真窗 11/13。[UI-287](../../../../auto-ui/docs/reports/plan-287.md) 已完成离线修复。结合 [Explorer-018](../../../../auto-explorer/docs/reports/plan-018.md) 复核 64、66、70 行与 68 对照。核 [Launcher-006](../../../../auto-launcher/docs/reports/plan-006.md) 75、77、79 行及 [Config-019](../../../../auto-os-config/docs/reports/plan-019.md) 141、143、145 行的候选等价性。

[OS-111](../../../../auto-os/docs/reports/plan-111.md) 来宾 A2R 两窗 10 格通过、AV 开发轨 10 格排除。OS-112 另核 Notes 中文保存与重开、Explorer 实际打开与冲突、Config 页面内 PTY。Linux 和来宾证据不能相互抵扣。两案独立在 Spark 归档，无需等待 Win 回签。

**原案边界**　[OS-105](../../../../auto-os/docs/plans/archive/105-m35-spark-apps-acceptance.md) 已归档 6/6。29 入口、28 产品、113 格、146 行，48 已验、6 失败、1 阻塞、91 未验。三个产品案接首发 9 个未验业务场景。AutoTerm 的版本差额和 S5b-K 另列，均不在这 9 行中。原五款的来源案、Man-007、Man-009、1413 已归档，具体分工见交接表。

<a id="windows"></a>

## 3. Win · 本机与联合签收

| 分线 | 计划与状态 | 先后与通过条件 |
|---|---|---|
| M3.5 W4 | [1401](../../plans/archive/1401-m35-windows-milestone-signoff.md) · **已归档 8/8** | W4 已签收：274 键全部闭项，221 通过 / 53 已批准不适用 / 0 失败 / 0 待验 / 0 受阻；W3a 15 项经 Windows 实测补跑与用户裁定。剩余项为债务 D-1401-01～04，结论已交 1420 |
| M3 J01 | [1418](../../plans/archive/1418-m3-language-candidate-acceptance.md) · **已归档 8/8** | 语言分母 47 文件 / 821 Case / 3,104 检查，与 1375 最终候选同分母。Windows 三端在 `e8fbe95a9e` 逐键同版通过并集 AV 753/753、直接 AC 636/636、A2R 670/670（AV 整组单次全绿未取得，torch 墙钟为开放债务 `D-1129-04`）；1078 退出预期 14→15 判失败、ARM64 记录被拒作 Windows 证据两项平台反控通过。T-04 十三个职责组一次通过。Aunix x86-64 原生实跑与回收已交。结论与开放项已交 1419 |
| M3 J03 | [1419](../../plans/archive/1419-m3-joint-milestone-signoff.md) · **已归档 7/7** | M3 有条件联合签收完成（[报告](../../reports/plan-1419.md)、[复审](../../reviews/plan-1419.md) final pass `f6b7b158`）：50 主项 49/49 前置归档、13 仓锁定（`d06-r05` 不重冻双列）、V-01～V-05 负控全过、`cargo t all` 34/35（`D-BATCH-1419-AAC-ROADMAP-PIN`）、`ace-syntax` 185/185 + `ace-source` 1,449/1,449 PASS；全部 OS-109 转交项与 `D-1129-04` 保持开放交 M4。阶段标签未建、正式 `v0.6` 未发 |
| M3.5 S5d | [1420](../../plans/1420-m35-joint-milestone-signoff.md) · drafting 0/8 · r4 | Win 统筹 Windows/x86-64 与 Aunix/x86-64，核 W4、1397、S5b 两份新交付、S5c、D7、L1/L2 和回退。T-04 收齐受影响的 ARM64 证据后才可完成 |

W1 [1399](../../plans/archive/1399-m35-windows-language-aac-acceptance.md)、W2 [1400](../../plans/archive/1400-m35-windows-native-abi-acceptance.md)、W3a [UI-278](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md)、W3b [OS-102](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md) 已归档。保留 UI-278 复审豁免、DEBT-024/025 和未覆盖范围。W4 [1401](../../plans/archive/1401-m35-windows-milestone-signoff.md) 已归档 8/8（2026-12-22，债务 D-1401-01～04），独立 WinGet [Man-008](../../../../auto-man/docs/plans/archived/008-install-windows-winget.md) 已归档 7/7（`auto-man@7178718`）。

<a id="aunix"></a>

## 4. Win · Aunix/x86-64 现场

| 顺序 | 计划与状态 | 动作 |
|---|---|---|
| — | [OS-109](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) · **已归档 6/6** | 候选经八批后续补做推进到 `d06-r05`（auto-os `15cf838`）。11 个安装/恢复键在 `d06-r03` 上有可复算证据；原首败 `OS109-CONFIG-FRESH-USER-NO-DEFAULTS` 已由 `auto-os-config` PLAN-020 修复并于 `d06-r05` 关闭，重验新暴露设置主题回读与系统信息为空两条债务，连同一组未验/不可测/受阻项归 `OS109-HANDOFF-OPEN-ITEMS`，按用户裁定转交 1419。 |

[OS-109](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) 已归档 6/6，候选 `d06-r05`。M3 的 Aunix 安装验收计划已归档，M3.5 新候选的 x86-64 差额由 1420 核对。[OS-108](../../../../auto-os/docs/plans/archive/108-m3-release-candidate-freeze.md) 已归档 9/9（auto-os `0f869dd`，候选 `d06-r03`）：四款 Wave 4 应用的 x86-64 包交叉制备，Phase 2 在本案内补齐 W4 退出判断的两条跨应用流程，冻结门禁与反控通过。范围注记：软件管理图形点选安装未实现（`OS108-INSTALL-UI-STATIC-GUI`），D05-A V-05/V-07 未执行（`OS108-HANDOFF-OS109-OPEN-ITEMS`），Explorer 主线并入缺口（`OS108-EXPLORER-A2R-EMITTER-GAPS`）。[UI-261](../../../../auto-ui/docs/plans/archive/261-m3-desktop-input-and-file-services.md) 已归档 7/7（`auto-ui@19329408b`），[OS-102](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md) 已归档 11/11，[OS-106](../../../../auto-os/docs/plans/archive/106-m3-first-integrated-image.md) 和 [OS-107](../../../../auto-os/docs/plans/archive/107-m3-counter-installed-matrix.md) 已归档 6/6。已有现场记录按采用版本复用。安装机菜单、升级和恢复由 Win 主办，后续差额按 1419 的裁定处理。若候选采用新的 Spark 修复，再复核受影响安装项。

<a id="sequence"></a>

## 5. 并行实施与交接

| 获准后的顺序 | Spark · 1445 | Spark · OS-112 | Win · 1420 |
|---|---|---|---|
| 1 · 并行准备 | T-01 定位原失败和候选 | T-01 建两组清单，T-02 Linux 与 T-03 来宾准备可并行 | T-01 建跨仓候选，核 D06、实测版和回退源 |
| 2 · 并行核查 | T-02、03、04 按写入边界并行，T-05 汇合出候选 | 先核基准和未受影响的旧记录 | T-02 核同源证据与 T-03 双宿主制备并行，可预查 T-04 的 x86-64 材料 |
| 3 · 候选复验 | T-06 独立复审，T-07 交最终版本，T-08 归档 | 收 1445 T-05 且各自准备完成后 T-04、05 并行。待 1445 T-07 后 T-06 对账，T-07、08 复审并交件 | 按实际差异补 Windows 与 Aunix x64 影响项。T-04 收 1445 最终版本和 OS-112 正式报告 |
| 4 · 联签 | 对新发现的问题提供归属和修复记录 | 只补受影响的 ARM64 缺证项 | T-03、04 齐备后 T-05 复算，T-06 独立复审，T-07 冻结回归，T-08 联签交接与归档 |

Spark 可先给候选，Win T-01 无需先给签字。两个 ARM64 环境各用独立工具目录、显示、配置根、端口和写层，共享图形或键鼠时错峰。共享文件只设一名写入者。三案各有一份 §9，版本变化撤回并复验受影响项。未决必验项或无依据的例外均保持未签。

<a id="handoff"></a>

### 分平台交接表

键后缀 W 指 Windows/x86-64，A 指 Aunix/x86-64，K 指 Aunix/ARM64 来宾。

| 键 | 来源 | 接收计划 | 需保留的验收内容 |
|---|---|---|---|
| 1413-W | [PLAN-1413 · 后端](../../plans/archive/1413-m35-spark-a2r-app-backend-stdlib.md) | [1399 · W1](../../plans/archive/1399-m35-windows-language-aac-acceptance.md)、[1400 · W2](../../plans/archive/1400-m35-windows-native-abi-acceptance.md) | **Windows 已闭环归档**（`1043/1043 PASS`，66/66 MSVC、82+6 TS/`tsready`、`plan727`）。 |
| B07-W | [Man-009 · B07](../../../../auto-man/docs/plans/archived/009-m3-public-av-a2r-rq.md) | [UI-278 · W3a](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md) | P-03 的 Windows 公开参数、默认执行器、独立窗与 RQ、双实例和非法组合拒绝。 |
| B07-A | [Man-009 · B07](../../../../auto-man/docs/plans/archived/009-m3-public-av-a2r-rq.md) | [OS-102 · W3b](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md)、[OS-106 · D04](../../../../auto-os/docs/plans/archive/106-m3-first-integrated-image.md)、[OS-107 · C02](../../../../auto-os/docs/plans/archive/107-m3-counter-installed-matrix.md) | P-02/P-03 的 x86-64 正路径、包、菜单与安装机双实例/断连重开。 |
| D05-W | [Man-007 · D05](../../../../auto-man/docs/plans/archived/007-install-app-and-featurepack.md) | [Man-008 · WinGet](../../../../auto-man/docs/plans/archived/008-install-windows-winget.md)、[UI-278 · W3a](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md) | UI-278 已验安装基础。WinGet 已归档，按实际提交复核采用版本。 |
| D05-A | [Man-007 · D05](../../../../auto-man/docs/plans/archived/007-install-app-and-featurepack.md) | [OS-108 · D06](../../../../auto-os/docs/plans/archive/108-m3-release-candidate-freeze.md) 已归档 9/9 | 冻结候选 `d06-r03`（auto-os `4bc8ea2`）已交 J01/J02，两条退出流程在安装机完成，复审通过附注记；Explorer 主线因 rust-ui 发射器缺口未并入「在终端打开」，候选以 r03 源提交为准，[UI-287](../../../../auto-ui/docs/reports/plan-287.md) 已交离线修复，安装差额由 Win 按实际候选核对 |
| C03-A | [Notes-010 · C03](../../../../auto-notes/docs/plans/archived/010-m3-notes-installed-recovery.md) | [UI-261 · B06](../../../../auto-ui/docs/plans/archive/261-m3-desktop-input-and-file-services.md)、[OS-106 · D04](../../../../auto-os/docs/plans/archive/106-m3-first-integrated-image.md)、[OS-107 · C02](../../../../auto-os/docs/plans/archive/107-m3-counter-installed-matrix.md)、[OS-109 · J02](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) | Notes 四格安装态与物理输入/文件服务验证；Spark 候选 `auto-notes@380ee25`（`src` `afcf38d5`）。 |
| C04-A | [Explorer-009 · C04](../../../../auto-explorer/docs/plans/archive/009-m3-explorer-a2r-file-flows.md) | [OS-108 · D06](../../../../auto-os/docs/plans/archive/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) | Explorer 菜单、文件关联、中文目录、205 项、冲突取消、权限/链接保护、下载与目录移交。 |
| C05-A | [Term-031 · C05](../../../../auto-term/docs/plans/archived/031-m3-terminal-installed-shell.md) | [OS-108 · D06](../../../../auto-os/docs/plans/archive/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) | Launcher → Explorer → AutoTerm 传中文空格目录、`pwd`/`stty`/`proof.txt`/exit 37/回收。 |
| C06-A | [Launcher-005 · C06](../../../../auto-launcher/docs/plans/archive/005-m3-launcher-activation-and-refresh.md) | [OS-108 · D06](../../../../auto-os/docs/plans/archive/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) | 安装目录增删卸载刷新、启动与聚焦、回执与双用户重登、跨应用目录参数链。 |
| C07-A | [Config-018 · C07](../../../../auto-os-config/docs/plans/archive/018-m3-settings-persistence-and-pty.md) | [OS-108 · D06](../../../../auto-os/docs/plans/archive/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) | 真实配置服务、双根隔离、故障恢复、系统生效重启持久化与终端会话。 |
| B08-W | [Term-030 · B08](../../../../auto-term/docs/plans/archived/030-m3-shared-linux-pty.md) | [UI-278 · W3a](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md) | **已修复通过**（`auto-term@053feba`，`engine_ffi_integration` 7/7）。 |
| B08-A | [Term-030 · B08](../../../../auto-term/docs/plans/archived/030-m3-shared-linux-pty.md) | [OS-102 · W3b](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md)、[OS-108 · D06](../../../../auto-os/docs/plans/archive/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) | **`OS-102` r2 已通过**（`auto-term@485e7fa` + `auto-ui@dacbe4d7d`，stock e2e、Rust + `exit 37`）。 |
| B09-W | [UI-286 · B09](../../../../auto-ui/docs/plans/archive/286-m3-graphics-media-devices.md) | [UI-278 · W3a](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md) | **已修复通过**（`auto-ui@46ff3192`，`plan116_av_package_media` 6/6，关闭 `DEBT-022`）。 |
| B09-A | [UI-286 · B09](../../../../auto-ui/docs/plans/archive/286-m3-graphics-media-devices.md) | [UI-261 · B06](../../../../auto-ui/docs/plans/archive/261-m3-desktop-input-and-file-services.md)、[OS-102 · W3b](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md)、[OS-108 · D06](../../../../auto-os/docs/plans/archive/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) | 核设备、缩放和平台播放。保留 OS102-B09A-MEDIA-RQ-RESIDUAL，非首发播放器端到端移交 M8 后。 |
| S5b-W | [OS-105 · S5b](../../../../auto-os/docs/plans/archive/105-m35-spark-apps-acceptance.md) | [UI-278 · W3a](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md) | 按 29 入口盘点、五款范围核实 Windows 支持和回退，W3a 原缺项已由 1401 闭项，1420 核换版差额。 |
| S5b-A | [OS-105 · S5b](../../../../auto-os/docs/plans/archive/105-m35-spark-apps-acceptance.md) | [OS-102 · W3b](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md) | OS-102 已核五款及 H4。非首发 48 键按 W3b 裁定记录，安装态差额仍走 OS-108、109。 |
| S5b-K | [OS-105](../../../../auto-os/docs/plans/archive/105-m35-spark-apps-acceptance.md)、[OS-110](../../../../auto-os/docs/plans/archive/110-m35-spark-window-validation.md)、[Explorer-018](../../../../auto-explorer/docs/plans/archive/018-m35-spark-window-file-operations.md)、[Launcher-006](../../../../auto-launcher/docs/plans/archive/006-m35-spark-launch-receipts.md)、[Config-019](../../../../auto-os-config/docs/plans/archive/019-m35-spark-window-settings-pty.md) | [OS-111](../../../../auto-os/docs/plans/archive/111-m35-aunix-arm64-first-apps.md)、[1445](../../plans/1445-m35-spark-explorer-aac-term-repairs.md) → [OS-112](../../../../auto-os/docs/plans/112-m35-spark-arm64-joint-revalidation.md) → [1420](../../plans/1420-m35-joint-milestone-signoff.md) | Spark 至 Aunix/ARM64 目标制备、来宾真实窗口、服务、拒绝与回退，OS-103 只作 Counter 基准。 |

<a id="after-m8"></a>

### M8 完成后再处理的 89 行

2026-12-22 用户裁定。保留 [AutoOS 逐入口交接表](../../../../auto-os/docs/plans/DEBTS.md#os105-after-m8) 与 [OS-105 原表](../../../../auto-os/docs/reports/plan-105-spark-ledger.json)。非首发 24 个入口共 **6 失败 + 1 阻塞 + 82 未验 = 89 行**。82 分为 21 个入口各缺 AV-RQ、A2R 独立窗、A2R-RQ 共 63 行，AV 独立窗仅覆盖子集 10 行，Musk、Jade Edit、Scape 原范围外 9 行。原 98 行等于首发 9 加非首发 89。

这些记录不作本轮或 M8 的完成门槛，不改原判，不提前开案。M8 完成后由 auto-os 清单负责人按当时版本交各产品仓。W3b 的 48 个不适用键、W3a 原 15 个待验键（已在 W4 闭项）与此清单各自对账，不能相互抵扣。首发或平台自身另有实证失败仍须处理。

## 6. 交接基线

**2026-12-23 复核**　以 [1419](../../reports/plan-1419.md) 和 [1401 §9](../../plans/archive/1401-m35-windows-milestone-signoff.md) 的最终记录覆盖下方旧排期。Win 另核 auto-lang、auto-launcher 的 `keep/d06-r03-source`，Explorer 的 `os-108-explorer-r03-source` 及发行仓 r05 `936e5b7b` 是否可供复现。仅本机可用时记录持有位置、映射和可复核依据。保留 `d06-r05` 原身份。

### 2026-12-22 交接基线

以下为历史快照，仅用于查找原始版本差异。

九仓远端主线核对快照（取号前，非候选锁）为 auto-lang `5731dc489`、auto-os `3138c5040`、auto-ui `f68ca88e4`、auto-man `e9602e06b`、auto-notes `380ee2567`、auto-explorer `f01a2310e`、auto-launcher `a75bb87ea`、auto-term `485e7fa36`、auto-os-config `d5523a69a`。auto-lang 和 auto-ui 用 master，其余用 main。执行以实际选版为准。

- **1401**　责任仓记录至增量 16。[OS-102 §9 T-11](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md#L472) 已移交增量 18，`actual.csv` 摘要 `8b57c2f5467ce88496e95322c997f2cbb2f4e9e86523d97846427c6842a9b936`。274 键中 206 通过、53 已批准不适用、0 失败、15 待验、0 受阻。W3b r14 为 70 通过、50 已批准不适用。由 Win 核原始文件及版本后正式入账。**Win 已入账（2026-12-22）**：增量 18～21 收齐后 274 键全部闭项（221 通过 / 53 已批准不适用 / 0 失败 / 0 待验 / 0 受阻），1401 已归档。
- **UI-261、D04、WinGet**　[OS-102 记录](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md#L421) 引用 auto-ui `19329408b`。OS-106 引用 auto-os-distro `655f416`，发行仓远端仍为 `1097f41c`。1401 增量 15 记 [Man-008](../../../../auto-man/docs/plans/archived/008-install-windows-winget.md) 归档 7/7、`7178718`，责任仓仍为 2/7。这三个提交本轮在远端未查到。**Win 本机核实（2026-12-22）**：`19329408b`（UI-261 已归档 7/7）在 auto-ui，`7178718`（Man-008 已归档 7/7）在 auto-man，`655f416` 在 auto-os-distro，三者均为 Win 本机尚未推送的提交，推送后远端可见。Man-008 单列，不增加开放份数。
