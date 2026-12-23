# M3 与 M3.5 未完成计划和执行顺序

2026-12-23 · 第 6 版 · [Win 接手入口](#win-start) · [M3](v06-m3-delivery-roadmap.md#windows-allocation) · [M3.5](v06-m35-delivery-roadmap.md#dispatch) · [Spark](#spark) · [Windows](#windows) · [Aunix x86-64](#aunix) · [交接表](#handoff) · [M8 后](#after-m8)

**共 7 份开放，Spark 5 份、Win 2 份，全部为草案、未开工。** Win 端 `1401`（W4）、`UI-261`（B06）、`OS-102`（W3b）、`OS-106`（D04）、`OS-107`（C02）、`OS-108`（D06）、`1418`（J01）、`OS-109`（J02）已归档。Win 侧下一个是 `1419`（J03 联签），其后是 `1420`（M3.5 终签）。本表不授权执行、发布、推送或操作桌面。

<a id="win-start"></a>

## Win 端接手入口

1. **先核版本。** 对照 §6 核默认分支、本机未推送提交、锁与实际采用包。保留在途工作树和未提交文件。核清后在干净主检出按仓执行 `git pull --rebase`。独立产品与 `git ls-tree -r HEAD -- apps` 的组合版本分列。
2. **当前主线。** M3 的两条签收线已交齐，下一个是 [1419](../../plans/1419-m3-joint-milestone-signoff.md)（J03 联签），待执行授权。[OS-108](../../../../auto-os/docs/plans/archive/108-m3-release-candidate-freeze.md)（D06）已归档 9/9；[OS-109](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md)（J02）在后续批次中把候选推进到 `d06-r05` 并归档 6/6，11 个安装/恢复键在 `d06-r03` 上有可复算证据，开放项归 `OS109-HANDOFF-OPEN-ITEMS`，其中设置主题回读与系统信息为空两条按用户裁定转交 1419 裁定。[1418](../../plans/archive/1418-m3-language-candidate-acceptance.md)（J01）已归档 8/8：三端逐键同版通过并集 AV 753/753、直接 AC 636/636、A2R 670/670，平台反控通过；AV 整组单次全绿未取得，torch 墙钟属开放债务 `D-1129-04`；实测提交 `e8fbe95a9e` 比 D06 冻结源多 14 个非测试代码文件，是否重冻由 D06 责任方与 J03 裁定。M3.5 的 W4 已签收，Win 侧只剩 `1420`。
3. **按目标收件。** 下方 17 个交接键中 6 个 W、10 个 A 归 Win。S5b-K 交 Spark 的 [OS-111](../../../../auto-os/docs/plans/111-m35-aunix-arm64-first-apps.md)，Win 在 [1420](../../plans/1420-m35-joint-milestone-signoff.md) 核回执。Windows 或 Aunix/x86-64 不替代 ARM64 来宾，亦不倒挂为 Spark 产品归档条件。
4. **交接回传。** 从各计划 §5～8 取验收合同，在 §9 区分原始记录与复验。保留来源、完整提交、锁、包和加载件摘要、命令、真实用例数、退出码、首败、修复、恢复和未验项。对换版只复用可证明等价的结果。

## 1. 统计口径

| 范围 | 原主项 | 原来源已归档 | 额外跟踪的计划文件 | 开放文件 | Spark | Win | 执行中 | 草案 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| M3 | 50 | 49 | 0 | 1 | 0 | 1 | 0 | 1 |
| M3.5 | 45 | 44 | 5 | 6 | 5 | 1 | 0 | 6 |
| 合计 | 95 | 93 | 5 | 7 | 5 | 2 | 0 | 7 |

原交付单元仍为 50 + 45。新五案补同一 S5b，分别计执行文件，不新增里程碑单元。原来源归档不代表补验或联合签收通过。UI-261（`auto-ui@19329408b`）与 1401（W4）在 Win 本机已归档，加 `OS-108`、`1418`、`OS-109` 后 M3 为 49/50 来源归档；对应提交尚未推送，见 §6。1413 支撑案已归档，独立 Man-008、ROS2 和 M4 不计入本表。

<a id="spark"></a>

## 2. Spark · 5 份草案

| 顺序 | 计划与进度 | 接收条件、职责与交付 |
|---|---|---|
| 1A | [OS-110](../../../../auto-os/docs/plans/110-m35-spark-window-validation.md) · 0/6 | Linux/ARM64 共用工具、CLI、RQ 宿主、包身份与回收。T-02 先交样例，随后重封 AutoTerm、核 Notes 和五款窗口层。与桌面适配协调共享入口 |
| 1B → 3 | [OS-111](../../../../auto-os/docs/plans/111-m35-aunix-arm64-first-apps.md) · 0/7 | 可并行做 KVM/QEMU、私有工具、Counter 和 Aunix/ARM64 环境准备。T-03 验目标制备，T-04 接其余四份同版交付后集中实跑五款，向 1420 交 S5b-K |
| 2A | [Explorer-018](../../../../auto-explorer/docs/plans/018-m35-spark-window-file-operations.md) · 0/6 | 接 OS-110 T-02，原台账 64、66、70，补打开、中文文件操作、冲突及权限恢复，核 68 的提示边界 |
| 2B | [Launcher-006](../../../../auto-launcher/docs/plans/006-m35-spark-launch-receipts.md) · 0/6 | 接 OS-110 T-02，原台账 75、77、79，核真实回执、回车启动、聚焦、防重复与拒绝 |
| 2C | [Config-019](../../../../auto-os-config/docs/plans/019-m35-spark-window-settings-pty.md) · 0/6 | 接 OS-110 T-02，原台账 141、143、145，核窗内保存、双根读回、异常恢复及 PTY |

**并行边界**　1A 与 1B 可并行，OS 仓分别用专树。2A、2B、2C 分属不同产品仓，可三路并行，不必等 OS-110 归档。各自使用隔离显示、配置根、服务端口与私有监听。共用键鼠或来宾时错峰。共享入口按文件单写，改版后只重验受影响消费者。1B 与 3 属同一 OS-111，不能重复开案。若现场登录未授权，仅阻塞 OS-111 的相应步骤。

**原案边界**　[OS-105](../../../../auto-os/docs/plans/archive/105-m35-spark-apps-acceptance.md) 已归档 6/6。29 入口、28 产品、113 格、146 行，48 已验、6 失败、1 阻塞、91 未验。三个产品案接首发 9 个未验业务场景。AutoTerm 的版本差额和 S5b-K 另列，均不在这 9 行中。原五款的来源案、Man-007、Man-009、1413 已归档，具体分工见交接表。

<a id="windows"></a>

## 3. Win · 本机与联合签收

| 分线 | 计划与状态 | 先后与通过条件 |
|---|---|---|
| M3.5 W4 | [1401](../../plans/archive/1401-m35-windows-milestone-signoff.md) · **已归档 8/8** | W4 已签收：274 键全部闭项，221 通过 / 53 已批准不适用 / 0 失败 / 0 待验 / 0 受阻；W3a 15 项经 Windows 实测补跑与用户裁定。剩余项为债务 D-1401-01～04，结论已交 1420 |
| M3 J01 | [1418](../../plans/archive/1418-m3-language-candidate-acceptance.md) · **已归档 8/8** | 语言分母 47 文件 / 821 Case / 3,104 检查，与 1375 最终候选同分母。Windows 三端在 `e8fbe95a9e` 逐键同版通过并集 AV 753/753、直接 AC 636/636、A2R 670/670（AV 整组单次全绿未取得，torch 墙钟为开放债务 `D-1129-04`）；1078 退出预期 14→15 判失败、ARM64 记录被拒作 Windows 证据两项平台反控通过。T-04 十三个职责组一次通过。Aunix x86-64 原生实跑与回收已交。结论与开放项已交 1419 |
| M3 J03 | [1419](../../plans/1419-m3-joint-milestone-signoff.md) · 草案 0/7 | Win 侧下一个，待执行授权。1418 与 OS-109 已交件：核两案同版结论与 J03 接收清单，裁定 `OS109-HANDOFF-OPEN-ITEMS` 中转交的两条设置项、D06 是否因 1418 实测提交多出的 14 个非测试代码文件而重冻，核回归、恢复与差额后联合签收 M3 |
| M3.5 S5d | [1420](../../plans/1420-m35-joint-milestone-signoff.md) · 草案 0/8 | 仅授权起草。1401 已签收；接 Spark 五案、S5c、D7、L1/L2，核四环境及范围裁定。无需等待 1419 |

W1 [1399](../../plans/archive/1399-m35-windows-language-aac-acceptance.md)、W2 [1400](../../plans/archive/1400-m35-windows-native-abi-acceptance.md)、W3a [UI-278](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md)、W3b [OS-102](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md) 已归档。保留 UI-278 复审豁免、DEBT-024/025 和未覆盖范围。W4 [1401](../../plans/archive/1401-m35-windows-milestone-signoff.md) 已归档 8/8（2026-12-22，债务 D-1401-01～04），独立 WinGet [Man-008](../../../../auto-man/docs/plans/archived/008-install-windows-winget.md) 已归档 7/7（`auto-man@7178718`）。

<a id="aunix"></a>

## 4. Win · Aunix/x86-64 现场

| 顺序 | 计划与状态 | 动作 |
|---|---|---|
| — | [OS-109](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) · **已归档 6/6** | 候选经八批后续补做推进到 `d06-r05`（auto-os `15cf838`）。11 个安装/恢复键在 `d06-r03` 上有可复算证据；原首败 `OS109-CONFIG-FRESH-USER-NO-DEFAULTS` 已由 `auto-os-config` PLAN-020 修复并于 `d06-r05` 关闭，重验新暴露设置主题回读与系统信息为空两条债务，连同一组未验/不可测/受阻项归 `OS109-HANDOFF-OPEN-ITEMS`，按用户裁定转交 1419。 |

[OS-109](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) 已归档 6/6，候选 `d06-r05`。Win 侧 Aunix 现场已无未完成计划。[OS-108](../../../../auto-os/docs/plans/archive/108-m3-release-candidate-freeze.md) 已归档 9/9（auto-os `0f869dd`，候选 `d06-r03`）：四款 Wave 4 应用的 x86-64 包交叉制备，Phase 2 在本案内补齐 W4 退出判断的两条跨应用流程，冻结门禁与反控通过。范围注记：软件管理图形点选安装未实现（`OS108-INSTALL-UI-STATIC-GUI`），D05-A V-05/V-07 未执行（`OS108-HANDOFF-OS109-OPEN-ITEMS`），Explorer 主线并入缺口（`OS108-EXPLORER-A2R-EMITTER-GAPS`）。[UI-261](../../../../auto-ui/docs/plans/archive/261-m3-desktop-input-and-file-services.md) 已归档 7/7（`auto-ui@19329408b`），[OS-102](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md) 已归档 11/11，[OS-106](../../../../auto-os/docs/plans/archive/106-m3-first-integrated-image.md) 和 [OS-107](../../../../auto-os/docs/plans/archive/107-m3-counter-installed-matrix.md) 已归档 6/6。已有现场记录按采用版本复用。安装机菜单、升级和恢复由 Win 主办，后续差额按 1419 的裁定处理。若候选采用新的 Spark 修复，再复核受影响安装项。

## 5. 并行实施与交接

- **Spark**　OS-110 ∥ OS-111 准备。OS-110 样例交 Explorer-018 ∥ Launcher-006 ∥ Config-019。四份 Linux 结果齐备后完成 OS-111 的来宾阶段。
- **Win**　OS-108、1418、OS-109 均已归档。下一个是 1419（J03 联签，待执行授权），其后 1420；1401 已签收，Spark 五案交付到位后按 §3 完成 1420。
- **2026-12-22 用户裁定**　Spark 继续做新规划的五案，Win 按上列顺序继续推进，两端再同步后确定收尾方式。

<a id="handoff"></a>

### 分平台交接表

键后缀 W 指 Windows/x86-64，A 指 Aunix/x86-64，K 指 Aunix/ARM64 来宾。

| 键 | 来源 | 接收计划 | 需保留的验收内容 |
|---|---|---|---|
| 1413-W | [PLAN-1413 · 后端](../../plans/archive/1413-m35-spark-a2r-app-backend-stdlib.md) | [1399 · W1](../../plans/archive/1399-m35-windows-language-aac-acceptance.md)、[1400 · W2](../../plans/archive/1400-m35-windows-native-abi-acceptance.md) | **Windows 已闭环归档**（`1043/1043 PASS`，66/66 MSVC、82+6 TS/`tsready`、`plan727`）。 |
| B07-W | [Man-009 · B07](../../../../auto-man/docs/plans/archived/009-m3-public-av-a2r-rq.md) | [UI-278 · W3a](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md) | P-03 的 Windows 公开参数、默认执行器、独立窗与 RQ、双实例和非法组合拒绝。 |
| B07-A | [Man-009 · B07](../../../../auto-man/docs/plans/archived/009-m3-public-av-a2r-rq.md) | [OS-102 · W3b](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md)、[OS-106 · D04](../../../../auto-os/docs/plans/archive/106-m3-first-integrated-image.md)、[OS-107 · C02](../../../../auto-os/docs/plans/archive/107-m3-counter-installed-matrix.md) | P-02/P-03 的 x86-64 正路径、包、菜单与安装机双实例/断连重开。 |
| D05-W | [Man-007 · D05](../../../../auto-man/docs/plans/archived/007-install-app-and-featurepack.md) | [Man-008 · WinGet](../../../../auto-man/docs/plans/archived/008-install-windows-winget.md)、[UI-278 · W3a](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md) | UI-278 已验安装基础。WinGet 见 1401 增量 15 的归档记录与 §6 同步差异。 |
| D05-A | [Man-007 · D05](../../../../auto-man/docs/plans/archived/007-install-app-and-featurepack.md) | [OS-108 · D06](../../../../auto-os/docs/plans/archive/108-m3-release-candidate-freeze.md) 已归档 9/9 | 冻结候选 `d06-r03`（auto-os `4bc8ea2`）已交 J01/J02，两条退出流程在安装机完成，复审通过附注记；Explorer 主线因 rust-ui 发射器缺口未并入「在终端打开」，候选以 r03 源提交为准，缺口在 auto-ui 立计划（债务 `OS108-EXPLORER-A2R-EMITTER-GAPS`） |
| C03-A | [Notes-010 · C03](../../../../auto-notes/docs/plans/archived/010-m3-notes-installed-recovery.md) | [UI-261 · B06](../../../../auto-ui/docs/plans/archive/261-m3-desktop-input-and-file-services.md)、[OS-106 · D04](../../../../auto-os/docs/plans/archive/106-m3-first-integrated-image.md)、[OS-107 · C02](../../../../auto-os/docs/plans/archive/107-m3-counter-installed-matrix.md)、[OS-109 · J02](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) | Notes 四格安装态与物理输入/文件服务验证；Spark 候选 `auto-notes@380ee25`（`src` `afcf38d5`）。 |
| C04-A | [Explorer-009 · C04](../../../../auto-explorer/docs/plans/archive/009-m3-explorer-a2r-file-flows.md) | [OS-108 · D06](../../../../auto-os/docs/plans/archive/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) | Explorer 菜单、文件关联、中文目录、205 项、冲突取消、权限/链接保护、下载与目录移交。 |
| C05-A | [Term-031 · C05](../../../../auto-term/docs/plans/archived/031-m3-terminal-installed-shell.md) | [OS-108 · D06](../../../../auto-os/docs/plans/archive/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) | Launcher → Explorer → AutoTerm 传中文空格目录、`pwd`/`stty`/`proof.txt`/exit 37/回收。 |
| C06-A | [Launcher-005 · C06](../../../../auto-launcher/docs/plans/archive/005-m3-launcher-activation-and-refresh.md) | [OS-108 · D06](../../../../auto-os/docs/plans/archive/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) | 安装目录增删卸载刷新、启动与聚焦、回执与双用户重登、跨应用目录参数链。 |
| C07-A | [Config-018 · C07](../../../../auto-os-config/docs/plans/archive/018-m3-settings-persistence-and-pty.md) | [OS-108 · D06](../../../../auto-os/docs/plans/archive/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) | 真实配置服务、双根隔离、故障恢复、系统生效重启持久化与终端会话。 |
| B08-W | [Term-030 · B08](../../../../auto-term/docs/plans/archived/030-m3-shared-linux-pty.md) | [UI-278 · W3a](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md) | **已修复通过**（`auto-term@053feba`，`engine_ffi_integration` 7/7）。 |
| B08-A | [Term-030 · B08](../../../../auto-term/docs/plans/archived/030-m3-shared-linux-pty.md) | [OS-102 · W3b](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md)、[OS-108 · D06](../../../../auto-os/docs/plans/archive/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) | **`OS-102` r2 已通过**（`auto-term@485e7fa` + `auto-ui@dacbe4d7d`，stock e2e、Rust + `exit 37`）。 |
| B09-W | [UI-286 · B09](../../../../auto-ui/docs/plans/archive/286-m3-graphics-media-devices.md) | [UI-278 · W3a](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md) | **已修复通过**（`auto-ui@46ff3192`，`plan116_av_package_media` 6/6，关闭 `DEBT-022`）。 |
| B09-A | [UI-286 · B09](../../../../auto-ui/docs/plans/archive/286-m3-graphics-media-devices.md) | [UI-261 · B06](../../../../auto-ui/docs/plans/archive/261-m3-desktop-input-and-file-services.md)、[OS-102 · W3b](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md)、[OS-108 · D06](../../../../auto-os/docs/plans/archive/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) | 核设备、缩放和平台播放。保留 OS102-B09A-MEDIA-RQ-RESIDUAL，非首发播放器端到端移交 M8 后。 |
| S5b-W | [OS-105 · S5b](../../../../auto-os/docs/plans/archive/105-m35-spark-apps-acceptance.md) | [UI-278 · W3a](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md) | 按 29 入口盘点、五款范围核实 Windows 支持和回退，W3a 未覆盖键交 1401。 |
| S5b-A | [OS-105 · S5b](../../../../auto-os/docs/plans/archive/105-m35-spark-apps-acceptance.md) | [OS-102 · W3b](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md) | OS-102 已核五款及 H4。非首发 48 键按 W3b 裁定记录，安装态差额仍走 OS-108、109。 |
| S5b-K | [OS-105](../../../../auto-os/docs/plans/archive/105-m35-spark-apps-acceptance.md)、[OS-110](../../../../auto-os/docs/plans/110-m35-spark-window-validation.md)、[Explorer-018](../../../../auto-explorer/docs/plans/018-m35-spark-window-file-operations.md)、[Launcher-006](../../../../auto-launcher/docs/plans/006-m35-spark-launch-receipts.md)、[Config-019](../../../../auto-os-config/docs/plans/019-m35-spark-window-settings-pty.md) | [OS-111](../../../../auto-os/docs/plans/111-m35-aunix-arm64-first-apps.md) → [1420](../../plans/1420-m35-joint-milestone-signoff.md) | Spark 至 Aunix/ARM64 目标制备、来宾真实窗口、服务、拒绝与回退，OS-103 只作 Counter 基准。 |

<a id="after-m8"></a>

### M8 完成后再处理的 89 行

2026-12-22 用户裁定。保留 [AutoOS 逐入口交接表](../../../../auto-os/docs/plans/DEBTS.md#os105-after-m8) 与 [OS-105 原表](../../../../auto-os/docs/reports/plan-105-spark-ledger.json)。非首发 24 个入口共 **6 失败 + 1 阻塞 + 82 未验 = 89 行**。82 分为 21 个入口各缺 AV-RQ、A2R 独立窗、A2R-RQ 共 63 行，AV 独立窗仅覆盖子集 10 行，Musk、Jade Edit、Scape 原范围外 9 行。原 98 行等于首发 9 加非首发 89。

这些记录不作本轮或 M8 的完成门槛，不改原判，不提前开案。M8 完成后由 auto-os 清单负责人按当时版本交各产品仓。W3b 的 48 个不适用键、W3a 的 15 个待验键与此清单各自对账，不能相互抵扣。首发或平台自身另有实证失败仍须处理。

## 6. 2026-12-22 交接基线

九仓远端主线核对快照（取号前，非候选锁）为 auto-lang `5731dc489`、auto-os `3138c5040`、auto-ui `f68ca88e4`、auto-man `e9602e06b`、auto-notes `380ee2567`、auto-explorer `f01a2310e`、auto-launcher `a75bb87ea`、auto-term `485e7fa36`、auto-os-config `d5523a69a`。auto-lang 和 auto-ui 用 master，其余用 main。执行以实际选版为准。

- **1401**　责任仓记录至增量 16。[OS-102 §9 T-11](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md#L472) 已移交增量 18，`actual.csv` 摘要 `8b57c2f5467ce88496e95322c997f2cbb2f4e9e86523d97846427c6842a9b936`。274 键中 206 通过、53 已批准不适用、0 失败、15 待验、0 受阻。W3b r14 为 70 通过、50 已批准不适用。由 Win 核原始文件及版本后正式入账。**Win 已入账（2026-12-22）**：增量 18～21 收齐后 274 键全部闭项（221 通过 / 53 已批准不适用 / 0 失败 / 0 待验 / 0 受阻），1401 已归档。
- **UI-261、D04、WinGet**　[OS-102 记录](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md#L421) 引用 auto-ui `19329408b`。OS-106 引用 auto-os-distro `655f416`，发行仓远端仍为 `1097f41c`。1401 增量 15 记 [Man-008](../../../../auto-man/docs/plans/archived/008-install-windows-winget.md) 归档 7/7、`7178718`，责任仓仍为 2/7。这三个提交本轮在远端未查到。**Win 本机核实（2026-12-22）**：`19329408b`（UI-261 已归档 7/7）在 auto-ui，`7178718`（Man-008 已归档 7/7）在 auto-man，`655f416` 在 auto-os-distro，三者均为 Win 本机尚未推送的提交，推送后远端可见。Man-008 单列，不增加开放份数。
