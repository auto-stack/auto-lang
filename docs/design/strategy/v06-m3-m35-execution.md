# M3 与 M3.5 联合签收及后续交接

2026-12-24 · 第 10 版 · [统一标签](#joint-tag) · [签收依据](#win-start) · [M3](v06-m3-delivery-roadmap.md#windows-allocation) · [M3.5](v06-m35-delivery-roadmap.md#dispatch) · [Spark](#spark) · [Windows](#windows) · [Aunix x86-64](#aunix) · [遗留债务](#sequence) · [交接表](#handoff) · [M8 后](#after-m8)

**M3 与 M3.5 已于 2026-12-24 正式收尾。** 95/95 个交付单元闭项，107/107 份主线计划归档。保留 [1419](../../reports/plan-1419.md) 和 [1420](../../reports/plan-1420.md) 的有条件签收结论及失败、排除、未验记录。16 仓共用阶段标签 `v0.6-M3.5`。正式 `v0.6` 仍在 M13 后同版联验。

<a id="win-start"></a>

## 签收依据与版本边界

1. **M3**　按 [1419 §1、§8](../../reports/plan-1419.md) 保留 `d06-r05` 和 D04 回退包。Windows AV 以同一 `source_state` 逐键通过并集 753/753 签收，原单轮失败与 OS-109 转交项继续保留。
2. **M3.5**　[1420 §3、§4](../../reports/plan-1420.md) 记录四个环境及采用版本。下方 17 个交接键按 6 个 W、10 个 A、1 个 K 分列。`1413-W`、`S5b-W`、`S5b-A` 已核对，`S5b-K` 签收时的两项来宾交互限制已由 OS-113 补验。
3. **签收后补案**　Spark 的 [OS-113](../../../../auto-os/docs/plans/archive/113-m35-spark-final-repairs-and-revalidation.md) 单列，保留 1420 原签收版本、分母和首败记录。

<a id="win-followup"></a>

### Windows 收尾复核

1. **两份 OS-113**　[Windows AutoScape 共享窗口](../../../../auto-os/docs/plans/archive/113-autoscape-desktop-shared-window-launch.md) 由 `f57d9eaae5` 变基为 `9bb379978e`，实现和归档文件逐字节不变。Spark 的[首发修复与 ARM64 复验](../../../../auto-os/docs/plans/archive/113-m35-spark-final-repairs-and-revalidation.md) 随 `a1b0c78` 交付。两案按完整文件名和提交区分，取号簿仍为 114。
2. **应用与发行件**　按 [OS-113 交付报告](../../../../auto-os/docs/reports/plan-113.md) 核对 Launcher `49a4b79d` 和 Config `0b9445f5`（实测 `30ca3d95`，变基到 Config-020 归档后补丁等价）。组合检查 28 个应用入口齐全，元数据核对 25 个子模块。主检出因 auto-scape 的本地状态文件首检失败，保留原文件后在同版干净检出完整校验 25/25。来宾矩阵复核 10 项 A2R 通过、10 项 AV 排除。`check_d06_candidate.py` 复核原 `d06-r05` 的 6 个应用、35 个载荷文件、ISO、包、发行源及 D04 的 22 项回退材料，退出 0。
3. **Windows 回归**　`master@36222dac65` 执行 `cargo t all`，35 次调用中 34 通过，执行 1,681 项，退出 1。Web `substr` 原失败用例及所在组 63/63 通过。唯一失败组为 AAC 与 case-pilot（37/44）。[批量收据](../../plans/.last-batch-regression.json)保留原始结果。7 项摘要失败移交 AACE 研发线，详见[债务与复验](#sequence)。

<a id="joint-tag"></a>

### 统一阶段标签 `v0.6-M3.5`

本次用一个附注标签记录 M3 与 M3.5 的收尾版本。1419 第 9 节的 `v0.6-M3` 是当时的单独打标提案，本轮不另建。各仓可用 `git rev-parse "v0.6-M3.5^{commit}"` 回读目标。分支上后续开发提交与阶段标签分别保留。

| 仓库 | 标签指向 | 采用依据 |
|---|---|---|
| auto-lang | 本页所在收尾提交 | 父提交 `36222dac65` 为 Windows 复验版本。1419 的 J01 实测 `e8fbe95a9e`、D06 钉源 `6766cd8286` 和 1420 实测 `e12e4d24b8` 分列保留 |
| auto-os | `c748e1d06635e6b4f5a32c5c86277da59d2955c1` | 两份 OS-113 合流后的桌面宿主及应用指针 |
| auto-ui | `e24eec1c91ddcc72e5a67e23c05eec11de3b8c01` | 1420 采用的 UI-289 和 Windows 宿主修复 |
| auto-scape | `d2b32365c436c2dede9131bb71bacefb3d1dc0f0` | 1420 的共享窗口配套版本 |
| auto-os-config | `0b9445f599cac54754c3c8ccd09300ccac1472b9` | OS-113 随包库验证与 Config-020 归档 |
| auto-launcher | `49a4b79d847885bd7c4c06eb3012de47d827e548` | OS-113 启动与迟到输入修复 |
| auto-explorer | `95b196f8d0e1a225bf8792d65e12718524ad83fd` | [复建的冻结树](#explorer-freeze)，单独标记，主线与组合指针不变 |
| auto-os-distro | `936e5b7b3d06ae8a3b53a287fc6b273a8e1b9a77` | D06 `d06-r05` 发行源 |
| auto-term | `65a115a994ef5a5a55e8d1c25320a3b2ad55e6d8` | OS-113 采用的侧车源 |
| auto-notes | `4e3d47e302b674379be4f42e65fd67621f7ecc0d` | OS-113 来宾业务实测版本 |
| auto-man | `ab21959abd065eac597d798bf482007734f76ced` | 1420 采用的 CLI |
| auto-web | `f5ea2536d59ec9147fb449eab28cabcbab81c5ae` | 1420 工具链依赖 |
| auto-down | `c4c9e89cad5e355e86bc1f167b612e75b0823872` | 1420 工具链依赖 |
| auto-get | `0b49579e97f08d701b1271f3b40519bd17c5209c` | 1419、OS-113 的消费依赖 |
| auto-todo | `6333ada05566ac695027a28d76051090da1025e6` | OS-113 的同版应用依赖 |
| auto-parser | `cbd94fc77c783c40fb03b61c97592140294377fe` | OS-113 工具链依赖，沿用当期版本 |

**适用范围**　应用标签记录签收及补案来源。原 x86-64 安装件继续采用 [1419 冻结清单](../../../../auto-os/docs/reports/plan-109-freeze.json)。本次未换包或重新安装，未将 Spark ARM64 结果计作新版在 Windows 或 Aunix x86-64 上的运行结果。今后采用新包时按实际差异复验 Launcher 启动、Config 随包库与 PTY、安装及回退。

## 1. 统计口径

| 里程碑 | 闭项单元 | 归档文件 | 未归档主线计划 | 联合签收 |
|---|---:|---:|---:|---|
| M3 | 50/50 | 50/50 | 0 | [1419 · J03](../../reports/plan-1419.md) |
| M3.5 | 45/45 | 57/57 | 0 | [1420 · S5d](../../reports/plan-1420.md) |
| 合计 | 95/95 | 107/107 | 0 | 两案均有条件签收 |

M3 按 [1419 §2](../../reports/plan-1419.md) 的 50 主项逐项计一次。M3.5 按原 50 份文件加已归档的五份 S5b 补案，再加本轮两案。X4 的两份文件合并计一项，S5b 各批仍计一项。1445 的 AAC 工作同时追踪 1419 的批量首败，文件仅在 M3.5 计一次。归档来源数不能用于推算验收通过率。[UI-287](../../../../auto-ui/docs/reports/plan-287.md)、1413、Man-008 等支撑交付单列。

**独立支撑案**　[Config-020](../../../../auto-os-config/docs/plans/archive/020-fresh-user-config-defaults.md) 已于 2026-12-24 归档（[交付报告](../../../../auto-os-config/docs/reports/plan-020.md)，`d5af935`）。新用户默认配置与保存读回在 OS-109 的 `d06-r05` 安装机复验通过。主题高亮、系统信息空值及下列 SD-03 集成问题各自跟踪。

<a id="spark"></a>

## 2. Spark · 首发修复和 ARM64 复验

| 责任仓与计划 | 状态 | 执行范围和交接 |
|---|---|---|
| auto-lang · [1445](../../plans/archive/1445-m35-spark-explorer-aac-term-repairs.md) | 已归档 8/8 | Linux/ARM64 定向修复。Explorer AV 文件打开、真实输入与 RQ 稳定性，AAC 1044 路线摘要与原 43 项回归，AutoTerm 目录和核心库版本绑定。[交付报告](../../reports/plan-1445.md)记录新增反控后的 44/44 结果 |
| auto-os · [OS-112](../../../../auto-os/docs/plans/archive/112-m35-spark-arm64-joint-revalidation.md) | 已归档 8/8 | Linux/ARM64 真窗和 KVM/QEMU Aunix/ARM64 来宾共用来源清单，[Linux 窗口 20/20，来宾 A2R 10 格通过、AV 10 格排除](../../../../auto-os/docs/reports/plan-112.md)。两项产品回归已交 1420 |
| auto-os · [OS-113](../../../../auto-os/docs/plans/archive/113-m35-spark-final-repairs-and-revalidation.md) | 已归档 8/8（`final pass`） | Spark 交付 Launcher AV（`49a4b79d`）、Config A2R 密封侧车（`30ca3d95`）及来宾 Notes/冻结 Explorer（`73807229`）四窗真实交互补验；[报告](../../../../auto-os/docs/reports/plan-113.md)记录 Linux `win-20` 20/20、ARM64 `s5bk` `10 pass + 10 excluded`（`reconcile_s5bk.py rc=0`、`audit-matrix rc=0`）。按 1420 T-04 的范围补交，变基后的版本见[收尾顺序](#win-followup) |

**Linux/ARM64 首发 9 行。** [OS-112 §3](../../../../auto-os/docs/reports/plan-112.md) 记录 6 行通过、3 行失败，另有对照 72 回归。[OS-113 §3、§6](../../../../auto-os/docs/reports/plan-113.md) 本轮首发 8 行通过，1 行沿用同源证据，3 行对照通过。窗口 20/20 单独计数。

| 来源与责任仓 | 首发业务行 | 对照与保留记录 |
|---|---|---|
| [Explorer-018](../../../../auto-explorer/docs/reports/plan-018.md) · auto-explorer | 66、70 通过。64 沿用 OS-112 同源通过证据，OS-113 四次调试重放失败仍保留 | 68 通过。仅用 [OS-112 实测源码](#explorer-freeze) |
| [Launcher-006](../../../../auto-launcher/docs/reports/plan-006.md) · auto-launcher | 75、77、79 通过，AV 启动回归已修复 | 72 恢复通过，保留缺少 `process.spawn` 绑定的首败 |
| [Config-019](../../../../auto-os-config/docs/reports/plan-019.md) · auto-os-config 与制包链 | 141、143、145 通过，A2R 清除 `AUTOTERM_ENGINE_DLL` 覆盖并核对随包库 | 139 通过，保留 SD-03 首败与 5 项侧车负控 |

**KVM/QEMU Aunix/ARM64。** [OS-111 §6](../../../../auto-os/docs/reports/plan-111.md) 的 Config PTY 已在 [OS-112](../../../../auto-os/docs/reports/plan-112.md) 验证。[OS-113 §4](../../../../auto-os/docs/reports/plan-113.md) 在独立窗和 RQ 补齐 Notes 中文保存与重开、冻结 Explorer 实际打开、接收与冲突处理，并复验密封 Config 的 PTY。保留 480×320 裁切和原自动化未发出 `xdg-open` 的记录，交互通过不代表小窗布局已修复。

**原案边界**　[OS-105](../../../../auto-os/docs/plans/archive/105-m35-spark-apps-acceptance.md) 已归档 6/6。29 入口、28 产品、113 格、146 行，48 已验、6 失败、1 阻塞、91 未验。三个产品案接首发 9 个未验业务场景。AutoTerm 的版本差额和 S5b-K 另列，均不在这 9 行中。原五款的来源案、Man-007、Man-009、1413 已归档，具体分工见交接表。

<a id="windows"></a>

## 3. Win · 本机与联合签收

| 分线 | 计划与状态 | 先后与通过条件 |
|---|---|---|
| M3.5 W4 | [1401](../../plans/archive/1401-m35-windows-milestone-signoff.md) · **已归档 8/8** | W4 已签收：274 键全部闭项，221 通过 / 53 已批准不适用 / 0 失败 / 0 待验 / 0 受阻；W3a 15 项经 Windows 实测补跑与用户裁定。剩余项为债务 D-1401-01～04，结论已交 1420 |
| M3 J01 | [1418](../../plans/archive/1418-m3-language-candidate-acceptance.md) · **已归档 8/8** | 语言分母 47 文件 / 821 Case / 3,104 检查，与 1375 最终候选同分母。Windows 三端在 `e8fbe95a9e` 逐键同版通过并集 AV 753/753、直接 AC 636/636、A2R 670/670（AV 整组单次全绿未取得，torch 墙钟为开放债务 `D-1129-04`）；1078 退出预期 14→15 判失败、ARM64 记录被拒作 Windows 证据两项平台反控通过。T-04 十三个职责组一次通过。Aunix x86-64 原生实跑与回收已交。结论与开放项已交 1419 |
| M3 J03 | [1419](../../plans/archive/1419-m3-joint-milestone-signoff.md) · **已归档 7/7** | M3 有条件联合签收完成（[报告](../../reports/plan-1419.md)、[复审](../../reviews/plan-1419.md) final pass `f6b7b158`）：50 主项 49/49 前置归档、13 仓锁定（`d06-r05` 不重冻双列）、V-01～V-05 负控全过、`cargo t all` 34/35（AAC 摘要失配，1445 修复后由 1420 复验关闭）、`ace-syntax` 185/185 + `ace-source` 1,449/1,449 PASS；全部 OS-109 转交项与 `D-1129-04` 保持开放交 M4。1419 签收时未建阶段标签，本次采用[统一标签](#joint-tag)，正式 `v0.6` 未发 |
| M3.5 S5d | [1420](../../plans/archive/1420-m35-joint-milestone-signoff.md) · **已归档 8/8** | [终审通过](../../reviews/plan-1420.md)。Windows `cargo t all` 34/35，`gate_passed=false`。AAC 与 case-pilot 44/44 通过，唯一失败为 Web `substr` 旧断言。两次批量首败各自保留 |

W1 [1399](../../plans/archive/1399-m35-windows-language-aac-acceptance.md)、W2 [1400](../../plans/archive/1400-m35-windows-native-abi-acceptance.md)、W3a [UI-278](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md)、W3b [OS-102](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md) 已归档。保留 UI-278 复审豁免、DEBT-024/025 和未覆盖范围。W4 [1401](../../plans/archive/1401-m35-windows-milestone-signoff.md) 已归档 8/8（2026-12-22，债务 D-1401-01～04），独立 WinGet [Man-008](../../../../auto-man/docs/plans/archived/008-install-windows-winget.md) 已归档 7/7（`auto-man@7178718`）。

<a id="aunix"></a>

## 4. Win · Aunix/x86-64 现场

| 顺序 | 计划与状态 | 动作 |
|---|---|---|
| — | [OS-109](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) · **已归档 6/6** | 候选经八批后续补做推进到 `d06-r05`（auto-os `15cf838`）。11 个安装/恢复键在 `d06-r03` 上有可复算证据；原首败 `OS109-CONFIG-FRESH-USER-NO-DEFAULTS` 已由 `auto-os-config` PLAN-020 修复并于 `d06-r05` 关闭，重验新暴露设置主题回读与系统信息为空两条债务，连同一组未验/不可测/受阻项归 `OS109-HANDOFF-OPEN-ITEMS`，按用户裁定转交 1419。 |

[OS-109](../../../../auto-os/docs/plans/archive/109-m3-installed-system-acceptance.md) 已归档 6/6，候选 `d06-r05`。M3 的 Aunix 安装验收计划已归档，1420 已核对 M3.5 候选的 x86-64 差额。[OS-108](../../../../auto-os/docs/plans/archive/108-m3-release-candidate-freeze.md) 已归档 9/9（auto-os `0f869dd`，候选 `d06-r03`）：四款 Wave 4 应用的 x86-64 包交叉制备，Phase 2 在本案内补齐 W4 退出判断的两条跨应用流程，冻结门禁与反控通过。范围注记：软件管理图形点选安装未实现（`OS108-INSTALL-UI-STATIC-GUI`），D05-A V-05/V-07 未执行（`OS108-HANDOFF-OS109-OPEN-ITEMS`），Explorer 主线并入缺口（`OS108-EXPLORER-A2R-EMITTER-GAPS`）。[UI-261](../../../../auto-ui/docs/plans/archive/261-m3-desktop-input-and-file-services.md) 已归档 7/7（`auto-ui@19329408b`），[OS-102](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md) 已归档 11/11，[OS-106](../../../../auto-os/docs/plans/archive/106-m3-first-integrated-image.md) 和 [OS-107](../../../../auto-os/docs/plans/archive/107-m3-counter-installed-matrix.md) 已归档 6/6。已有现场记录按采用版本复用。安装机菜单、升级和恢复由 Win 主办，后续差额按 1419 的裁定处理。若候选采用新的 Spark 修复，再复核受影响安装项。

<a id="sequence"></a>

## 5. 遗留债务与后续复验

[1420 第 7 节](../../reports/plan-1420.md)登记的三项回归均已按各自范围复验关闭。下表另列签收之后引入的 AAC 摘要问题，其状态为开放，交 [AACE 研发线](../78-v06-aace-and-product-architecture.md#aace-dev)处理。详细条件见[债务台账](../../plans/KNOWN-DEBT-AND-RISKS.md)。

| 编号 | 责任方 | 复验范围 |
|---|---|---|
| `D-M35-OS112-LAUNCHER-AV` | auto-launcher | **Spark 已关闭**。OS-113 第 72、75 行独立窗与 RQ 均通过 |
| `D-M35-OS112-CONFIG-A2R-SD03` | auto-os-config 与制包链 | **Spark 已关闭**。OS-113 第 143、145 行密封侧车通过 |
| `D-BATCH-1420-WEB-SUBSTR-TEST` | Windows · a2x-rust / PLAN-041 | **已关闭**。1440 r2 修复后 Linux 61/61，Windows 整批中的 `auto-generation-core` 63/63，原 1420 批次仍为 34/35 |
| `D-BATCH-1440-AACE-DESIGN59-PIN` | AACE · AAC 1044 | **已关闭**。[1456](../../plans/archive/1456-m4-aace-baseline-reconciliation.md) 在两线分别核准并重绑：`master@802916714b`、`aace-dev@a6e6c78749`，各 45/45，985 冻结段与反控保留。M3/M3.5 未重开 |

- **历史债务**　[1401](../../plans/archive/1401-m35-windows-milestone-signoff.md) 的 `D-1401-01～04` 涉及 Windows 打包、Notes 逐字输入、共用 target 的 Web 源定位及 UI-271 平台断言。[1419 §8](../../reports/plan-1419.md) 的 AV 超时 `D-1129-04` 和 OS-108/109 的安装、应用、恢复及观察项按原状态转交各责任仓。
- **已复验关闭**　S-07 规范摘要在 [1400](../../plans/archive/1400-m35-windows-native-abi-acceptance.md) 整批 35/35 中复验通过。1419 的 AAC 摘要由 1445 修复，1420 复验 44/44。两次修复均保留各自首次失败。
- **来宾补验**　Notes 与 Explorer 的对应业务已在 [Spark 来宾](#spark) 补验。非首发 89 行按[原裁定](#after-m8)移交。

**两端批次分开核对。** [1440 的 Spark 批次](../../reports/plan-1440.md) 与 [1420 的 Windows 批次](../../reports/plan-1420.md)和本次 Windows 回签分别保留原始结论。检查 [回归记录](../../plans/.last-batch-regression.json) 时同时核对平台和覆盖提交。1440 T-11 所需历史对象 `e45399a633a1dcf74f70943cf2d2c663791589a6` 在 Spark 缺失，由维护者核对来源，详见[债务台账](../../plans/KNOWN-DEBT-AND-RISKS.md)。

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
| S5b-W | [OS-105 · S5b](../../../../auto-os/docs/plans/archive/105-m35-spark-apps-acceptance.md) | [UI-278 · W3a](../../../../auto-ui/docs/plans/archive/278-m35-windows-ui-desktop-acceptance.md) | 按 29 入口盘点、五款范围核实 Windows 支持和回退，W3a 原缺项已由 1401 闭项，1420 已核换版差额。 |
| S5b-A | [OS-105 · S5b](../../../../auto-os/docs/plans/archive/105-m35-spark-apps-acceptance.md) | [OS-102 · W3b](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md) | OS-102 已核五款及 H4。非首发 48 键按 W3b 裁定记录，安装态差额仍走 OS-108、109。 |
| S5b-K | [OS-105](../../../../auto-os/docs/plans/archive/105-m35-spark-apps-acceptance.md)、[OS-110](../../../../auto-os/docs/plans/archive/110-m35-spark-window-validation.md)、[Explorer-018](../../../../auto-explorer/docs/plans/archive/018-m35-spark-window-file-operations.md)、[Launcher-006](../../../../auto-launcher/docs/plans/archive/006-m35-spark-launch-receipts.md)、[Config-019](../../../../auto-os-config/docs/plans/archive/019-m35-spark-window-settings-pty.md) | [OS-111](../../../../auto-os/docs/plans/archive/111-m35-aunix-arm64-first-apps.md)、[1445](../../plans/archive/1445-m35-spark-explorer-aac-term-repairs.md) → [OS-112](../../../../auto-os/docs/plans/archive/112-m35-spark-arm64-joint-revalidation.md) → [1420](../../plans/archive/1420-m35-joint-milestone-signoff.md) | Spark 至 Aunix/ARM64 目标制备、来宾真实窗口、服务、拒绝与回退，1420 已核对矩阵及恢复证据。签收后的 [OS-113](../../../../auto-os/docs/reports/plan-113.md) 已补齐两项来宾交互。OS-103 仅作 Counter 基准。 |

<a id="after-m8"></a>

### M8 完成后再处理的 89 行

2026-12-22 用户裁定。保留 [AutoOS 逐入口交接表](../../../../auto-os/docs/plans/DEBTS.md#os105-after-m8) 与 [OS-105 原表](../../../../auto-os/docs/reports/plan-105-spark-ledger.json)。非首发 24 个入口共 **6 失败 + 1 阻塞 + 82 未验 = 89 行**。82 分为 21 个入口各缺 AV-RQ、A2R 独立窗、A2R-RQ 共 63 行，AV 独立窗仅覆盖子集 10 行，Musk、Jade Edit、Scape 原范围外 9 行。原 98 行等于首发 9 加非首发 89。

这些记录不作本轮或 M8 的完成门槛，不改原判，不提前开案。M8 完成后由 auto-os 清单负责人按当时版本交各产品仓。W3b 的 48 个不适用键、W3a 原 15 个待验键（已在 W4 闭项）与此清单各自对账，不能相互抵扣。首发或平台自身另有实证失败仍须处理。

<a id="baseline"></a>

## 6. 交接基线

**2026-12-24 复核**　以 [1419 §3](../../reports/plan-1419.md)、[1401 §9](../../plans/archive/1401-m35-windows-milestone-signoff.md) 和 [1420 §3](../../reports/plan-1420.md) 为准。D06 保留 `d06-r05` 的发行仓提交 `936e5b7b3d`、auto-lang 和 auto-launcher 的 `keep/d06-r03-source`、Explorer 的 `os-108-explorer-r03-source`。后续主线版本及修复分别核对，不回写历史冻结清单。

**远端复核**　2026-12-24 已回读发行仓 `origin/main@936e5b7b3d`。下方历史快照涉及的 UI-261 `19329408b`、Man-008 `7178718` 和 D04 `655f416` 均已在对应远端主线的历史中。

<a id="explorer-freeze"></a>

### Explorer 冻结版与复建记录

本期使用 `auto-explorer@73807229fa264ab7dd716a8212fb9543d1f07e24`，完整 Git tree 为 `7d3ba5c1a02163273057ecbefe93c50e91dc83dc`。保留 1445 的打开修复。Win 后续改进独立开发，合入主线也不自动改变 M3.5 候选。无需回退任何仓库或修改当前 Explorer 组合指针。历史 D06 仍按 1419 处理。

原提交无法从远端取回。本次按 [OS-113](../../../../auto-os/docs/plans/archive/113-m35-spark-final-repairs-and-revalidation.md) §5.1、V-01 从 `02d8886` 加 `43ec914..0afd1d5` 的完整补丁在独立副本复建。补丁 36,435 字节，SHA-256 `fd8a5beec17207bca6eef2581f6bb29b14cb8944f0399d299911f471ccccfe0e`。重建提交 `95b196f8d0` 的完整 Git 树与实测树一致。现有组合 `0afd1d5` 包含额外前端改动，只作对照。复建失败、装载错版或必须改变冻结源码时，保留该项未签并提交最小差额裁定，其他项照常推进。

### OS-112 交付快照

**2026-12-24 OS-112 历史快照。** OS-113 的新组合版本见[收尾顺序](#win-followup)。1420 已归档，签收版本以其报告为准。变基映射和原树重建方法见 `git -C auto-os show -s bed56a4`。

| 仓库 | OS-112 采用版本 | 推送版本与核对重点 |
|---|---|---|
| auto-lang / auto-ui | `78868e886` / `ec3e7987` | 主线交接 `e5ae770c9` / `ec3e7987`。语言仓至交接版仅文档差异，后续代码另核 |
| auto-os | 基线 `9a1f76e`，复审 `a25948a` | 复审对应 `b83ade8`，归档清理 `3fd19df` → `e753f18`，15 个补丁等价。`bed56a4` 同步三个应用指针和 `apps.pins.json` |
| auto-explorer | `7380722`，M3.5 固定源 | `0afd1d5` 已入组合，含 `b704293` 前端差异。仅取冻结树制备，核实际消费路径 |
| auto-term / auto-notes | `65a115a` / `4e3d47e` | 同版已入组合。核包内核心库身份与 Notes 真实保存、重开 |
| auto-launcher / auto-os-config | `ca9de3b` / `ebdc161` | 独立仓与实测版相同，`bed56a4` 组合指针仍为 `7d20c1e` / `1afc719`。逐项查实际消费版本 |
| auto-parser 与其余依赖 | `cbd94fc` | 按 [OS-112 §2](../../../../auto-os/docs/reports/plan-112.md) 取依赖和工具版本。后续 M4 开发提交另核 |

组合交接已核 25 个顶层子模块、Notes 内层依赖和 28 个登记路径。旧 Bash 浅层统计仍报 24/28，见 [OS101-SOURCES](../../../../auto-os/docs/plans/DEBTS.md)。版本核对不代替真窗或安装验收。

### 2026-12-22 交接基线

以下为历史快照，仅用于查找原始版本差异。

九仓远端主线核对快照（取号前，非候选锁）为 auto-lang `5731dc489`、auto-os `3138c5040`、auto-ui `f68ca88e4`、auto-man `e9602e06b`、auto-notes `380ee2567`、auto-explorer `f01a2310e`、auto-launcher `a75bb87ea`、auto-term `485e7fa36`、auto-os-config `d5523a69a`。auto-lang 和 auto-ui 用 master，其余用 main。执行以实际选版为准。

- **1401**　责任仓记录至增量 16。[OS-102 §9 T-11](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md#L472) 已移交增量 18，`actual.csv` 摘要 `8b57c2f5467ce88496e95322c997f2cbb2f4e9e86523d97846427c6842a9b936`。274 键中 206 通过、53 已批准不适用、0 失败、15 待验、0 受阻。W3b r14 为 70 通过、50 已批准不适用。由 Win 核原始文件及版本后正式入账。**Win 已入账（2026-12-22）**：增量 18～21 收齐后 274 键全部闭项（221 通过 / 53 已批准不适用 / 0 失败 / 0 待验 / 0 受阻），1401 已归档。
- **UI-261、D04、WinGet**　[OS-102 记录](../../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md#L421) 引用 auto-ui `19329408b`。OS-106 引用 auto-os-distro `655f416`，发行仓远端仍为 `1097f41c`。1401 增量 15 记 [Man-008](../../../../auto-man/docs/plans/archived/008-install-windows-winget.md) 归档 7/7、`7178718`，责任仓仍为 2/7。这三个提交本轮在远端未查到。**Win 本机核实（2026-12-22）**：`19329408b`（UI-261 已归档 7/7）在 auto-ui，`7178718`（Man-008 已归档 7/7）在 auto-man，`655f416` 在 auto-os-distro，三者均为 Win 本机尚未推送的提交，推送后远端可见。Man-008 单列，不增加开放份数。
