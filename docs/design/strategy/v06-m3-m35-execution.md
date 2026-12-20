# M3 与 M3.5 未完成计划和执行顺序

2026-12-20 · 第 1 版 · [M3 路线](v06-m3-delivery-roadmap.md#windows-allocation) · [M3.5 路线](v06-m35-delivery-roadmap.md#dispatch) · [主机分工](../83-spark-native-linux-and-arm64.md#spark-first)

**优先处理版本和启动入口。** Spark 先核 1410 回执，启动 OS-105 的版本核对、Man-009 公开入口和 TERM-030 双消费者 PTY。Windows 先接 1413 的验证，1401 继续冻结范围，预约 UI-261 与 OS-102 的 Aunix 现场。前述顺序是排期，草案尚未启动。

## 1. 统计口径

| 范围 | 主项总数 | 已归档 | 未闭主项 | Spark 主办 | Windows 主办（含 Aunix） |
|---|---:|---:|---:|---:|---:|
| M3 | 50 | 34 | 16 | 9 | 7 |
| M3.5 | 45 | 38 | 7 | 1 | 6 |
| 主项合计 | 95 | 72 | 23 | 10 | 13 |
| 另列未归档支撑案 | — | — | 2 | 1 | 1 |
| **本次排期** | — | — | **25** | **11** | **14** |

按计划文件逐一核对，16 份 drafting、7 份 executing、2 份 reviewed。新拟 13 份，另有 1418、1419、1420 三份已有草案。下表的进度采用文件头 current_step/total_steps。UI-261 正在第 5 步，实际完成 4 项。S5b 产品子案已有交付，汇总案 OS-105 尚在草拟。1410、1413 按下一责任端各计一次，未重复计入主线。M3 的 C08～C10 属选配，未选入。其他里程碑、产品独立增强和通用积压不计。

**顺序读法**　0 为上轮交接。1 可先做范围核实、夹具或独立实现，实际依赖以每行和原计划为准。2～6 按前置交付推进，不要求整批同时结束。M3.5 终签走独立路径。每案保留一名写入者，图形会话、重构建与批量窗口错开。排期不授权执行、升级组合版本或发布。

<a id="spark"></a>

## 2. Spark 主办 11 份

| 顺序 | 范围 | 计划 | 状态 | 下一步与依赖 |
|---|---|---|---|---|
| 0 | 衔接 | [PLAN-1410 · Web 列表](../../plans/archive/1410-web-lib-list-terminal.md) | archived 5/5 | 已归档，Spark 清理见计划 §9。Windows 本机清理及十号批次核查由 Windows 主检出承接，不重复跑已验项。 |
| 1 | M3.5 | [OS-105 · S5b](../../../../auto-os/docs/plans/105-m35-spark-apps-acceptance.md) | drafting 0/6 | 立即清点 29 入口与产品 pin，先收五款开发证据，再逐批核其余 23 款。向 W3a、W3b 滚动交件。 |
| 1 | M3 | [Man-009 · B07](../../../../auto-man/docs/plans/009-m3-public-av-a2r-rq.md) | drafting 0/6 | 接 B02～05，核 AV 和安装包公开入口。先交最小四格给 D04，再核目标复验。 |
| 1 | M3 | [Term-030 · B08](../../../../auto-term/docs/plans/archived/030-m3-shared-linux-pty.md) | archived 6/6 | Spark ARM64 已交（共用 `libautoterm_core.so` `de5be768...`，`auto-lang@0d6835774`、`auto-ui@2533efae`、`auto-term@d75a00ba`）；已向 C05、C07 交可用库与失败合同。Aunix x86-64（V-04）与 Windows 4 例原生回归待目标机回验。 |
| 1 | M3 | [UI-286 · B09](../../../../auto-ui/docs/plans/archive/286-m3-graphics-media-devices.md) | archived 6/6 | Spark 已交并完成补验（`auto-ui@d056b46a`）：X11 真窗两档缩放 × tiny-skia、wgpu+NVIDIA GB10、wgpu+lavapipe（含真实适配器观测），嵌套 Weston 纯 Wayland 两档缩放（scale 1/2），真实 `libmpv` 解码（`mpv_engine` 11/11 + `mpv_contract` 15/15，0 SKIP），`mpv-native` 单特性编译与 2× 中文字形物理栅格化均已收口。仅余 Aunix x86-64 / Windows V-04（`plan116_av_package_media`）与宿主禁发合成键鼠限制，待 Windows 侧收尾后并入 [D06](../../../../auto-os/docs/plans/108-m3-release-candidate-freeze.md) 能力表。 |
| 1 | M3 | [Man-007 · D05](../../../../auto-man/docs/plans/007-install-app-and-featurepack.md) | executing 0/9 | 仅恢复 D05 的 T-01 依赖与真实后台接线核查。D03 已归档。B07、D04 齐备后在 Aunix 验用户级安装、更新、卸载。 |
| 1 | M3 | [Notes-010 · C03](../../../../auto-notes/docs/plans/010-m3-notes-installed-recovery.md) | drafting 0/6 | 立即交 Notes 版本、服务和数据根供 D04，B06、B07、D04 到位后核中文、附件和恢复。 |
| 1 | M3 | [Explorer-009 · C04](../../../../auto-explorer/docs/plans/009-m3-explorer-a2r-file-flows.md) | drafting 0/6 | 使用 UI-285 补 Explorer 两个 A2R 真窗，核文件与权限。W3 四格、B06 就绪后核安装及打开。 |
| 1 | M3 | [Launcher-005 · C06](../../../../auto-launcher/docs/plans/005-m3-launcher-activation-and-refresh.md) | drafting 0/6 | 使用 UI-285 补 Launcher 两个 A2R 真窗、宿主反馈和历史。D04 与 C04、C05 阶段件就绪后联验。 |
| 1 | M3 | [Config-018 · C07](../../../../auto-os-config/docs/plans/018-m3-settings-persistence-and-pty.md) | drafting 0/6 | 补 Config 两个 A2R 真窗、真实配置服务和恢复。接 B08 后验终端，W3 就绪后验安装。 |
| 2 | M3 | [Term-031 · C05](../../../../auto-term/docs/plans/031-m3-terminal-installed-shell.md) | drafting 0/6 | 接 B08 的可用 PTY 与 W3 四格，验证指定目录、重开和真实退出。与 C04、C06 共用一次链路实测。 |

**并发建议**　先分三个互不重叠的写入面。OS-105 只核来源与交付记录；Man-009 主写 CLI，Man-007 先复查历史前置，等接口稳定再改共享面；TERM-030 主写终端共用层，TERM-031 接手后再改共用文件。UI-286 可先准备设备与样本。Notes、Explorer、Launcher、Config 的工程各自隔离，窗口串行。应用仓只交已验证的阶段结果给 OS-105，安装态仍要等 D04 和相应前置。

<a id="windows"></a>

## 3. Windows 本机或统筹签收 8 份

| 顺序 | 范围 | 计划 | 状态 | 下一步与依赖 |
|---|---|---|---|---|
| 0 | 衔接 | [PLAN-1413 · 后端](../../plans/1413-m35-spark-a2r-app-backend-stdlib.md) | reviewed 5/6 | Spark 已合入，Windows 在当前组合重跑 V-04 四组，核 Node、空 stderr、超时和 MSVC 首败。结果回传后核 T-06。 |
| 1 | M3.5 | [1401 · W4](../../plans/1401-m35-windows-milestone-signoff.md) | executing 2/8 | W4 现在先做 T-03 冻结和差额分派，纳入最新 UI、语言和 OS。四份正式分项和 H4 收齐后才能签。 |
| 1 | M3.5 | [1399 · W1](../../plans/1399-m35-windows-language-aac-acceptance.md) | executing 5/8 | W1 按 T-06 核 Windows 语言、标准库和可移植 AAC。接 W4 冻结，分列 1386 的 Linux 工具验证。 |
| 1 | M3.5 | [1400 · W2](../../plans/1400-m35-windows-native-abi-acceptance.md) | executing 5/8 | W2 按 T-06 核 Win64 ABI、缓存和 DLL。1417 已关闭 D-1385-01，按冻结差额补验。 |
| 1 | M3.5 | [UI-278 · W3a](../../../../auto-ui/docs/plans/278-m35-windows-ui-desktop-acceptance.md) | executing 1/9 | W3a 可并行准备 T-02、05。预约 A/B/A、原生 168/96 DPI、实例和恢复，收 S5b 分批结果。 |
| 5 | M3 | [1418 · J01](../../plans/1418-m3-language-candidate-acceptance.md) | drafting 0/8 | J01 接 D06、A09 与 B10，核语言、三端、标准库、历史债和回归，和 J02 并行。 |
| 6 | M3 | [1419 · J03](../../plans/1419-m3-joint-milestone-signoff.md) | drafting 0/7 | J03 在 J01、J02 都交回同版结论后复核差额、批量回归和联合签收。 |
| 独立终签 | M3.5 | [1420 · S5d](../../plans/1420-m35-joint-milestone-signoff.md) | drafting 0/8 | S5d 接 W4、S5b、S5c、D7、L1/L2 及同版证据，核三机、拒绝和回退。与 M3 的 J03 分开。 |

1401 增量 08 的 271 键按 47、45、59、120 分派给 W1、W2、W3a、W3b。键数代表待对账范围。1399 的 1386 宿主隔离 21/21，Linux 原工具组另核同版；1400 已收到 1417 修复及 1391、1398 的早验。上述早验均在最终冻结前。Windows 不执行 Linux/WSL 测试。1413 的同版组合见[报告](../../reports/plan-1413.md)，须保留 Node 缺件、单例空错误输出、超时及首次失败记录。

<a id="aunix"></a>

## 4. Windows 统筹、Aunix x64 实机验收 6 份

| 顺序 | 范围 | 计划 | 状态 | 下一步与依赖 |
|---|---|---|---|---|
| 1 | M3 | [UI-261 · B06](../../../../auto-ui/docs/plans/261-m3-desktop-input-and-file-services.md) | executing 5/7 | B06 当前等待真实 COSMIC 登录。T-05 自动化已有记录，补 IME、剪贴板、拖放、文件选择与取消后再复审。 |
| 1 | M3.5 | [OS-102 · W3b](../../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md) | executing 1/11 | W3b 先做 T-02 与 V-09。T-05/06 接 H3 核真实菜单、换代和恢复，T-07 分批收应用。T-08～11 完成后交 H4。 |
| 2 | M3 | [OS-106 · D04](../../../../auto-os/docs/plans/106-m3-first-integrated-image.md) | drafting 0/6 | 先预审包与镜像配置。接 D01、B05、B07、Counter 和 Notes 候选。采用 Spark 包前等 H4，空盘交首份安装机。 |
| 3 | M3 | [OS-107 · C02](../../../../auto-os/docs/plans/107-m3-counter-installed-matrix.md) | drafting 0/6 | D04 后先跑 Counter 键鼠、双实例与宿主恢复，联同 C03 交 W3 八格。 |
| 4 | M3 | [OS-108 · D06](../../../../auto-os/docs/plans/108-m3-release-candidate-freeze.md) | drafting 0/6 | D02～05、入选应用、B09、A09 就绪后冻结同版 ISO、应用、锁和恢复清单，交 J01/J02。 |
| 5 | M3 | [OS-109 · J02](../../../../auto-os/docs/plans/109-m3-installed-system-acceptance.md) | drafting 0/6 | 接 D06，复验安装、断介质、更新、回退和数据恢复，交同版结论。 |

Windows 侧维护发行仓与虚拟机，Aunix 普通用户完成 Wayland、真实输入、装载、安装和恢复。Spark 的交叉构建、嵌套 Weston 和 ARM64 来宾不能代替这些现场结果。D04、D06、J02 的跨仓计划统一登记在 AutoOS，发行配置的实现仍归 Windows 负责的 auto-os-distro。C03～07 和 D05 也有目标机回验，按主办端只计一次。

## 5. 交接顺序与剩余风险

1. **M3 首份镜像**　B07 先用隔离包和 Counter 验四条公开路径。C03 先交 Notes 候选和服务，不等待自己的安装验证。B06 独立补真实输入。OS-102 的 H4 独立验 H3 候选。D04 再使用这些前期结果装机，交 C02、C03 组成八格。
2. **M3 业务与发行**　W3 八格通过后，C04～07 在已装系统复验。联合验证 Launcher → Explorer → 指定目录 AutoTerm 与 D05 的用户软件安装、升级、卸载。B09 交目标设备结果。D06 核冻结版本后，1418 和 OS-109 并行，均通过后交 1419。
3. **M3.5 应用**　[OS-101](../../../../auto-os/docs/reports/m35-linux-product-inventory.md) 的 29 入口、28 产品中先核五款。Notes、AutoTerm 已有四格记录，另三款有 AV 两格，[UI-285](../../../../auto-ui/docs/reports/plan-285.md) 完成双应用编译和离窗探针。先补三款共六格 A2R 真实窗口，再按版本复验，保留设备、服务和恢复差额。其余 23 款按编辑阅读、媒体、工具和其他四批交付，重叠入口只按产品计一次。M3.5 后续批次不自动扩充 M3 首发。
4. **M3.5 签收**　OS-105 按批交输入，不等安装态计划归档。1401 先冻结再补差，收四份正式分项含 H4。1420 接 W4、S5b、S5c、D7、L1/L2，核重建、拒绝、回退和完整分母。任一必验缺口保持开放。
5. **语言差额**　由 1420 核 [D-1405-01](../../plans/KNOWN-DEBT-AND-RISKS.md) 零 CRT 直接 AC 异步端口和 [1412](../../reports/plan-1412.md) 的六项 CPython 异常文案差异。Spark 先核实际 provider、链接和两版解释器的相同输入与预期，保留未通过及范围裁定。需要独立修复时按 [auto-lang 取号规则](../../../AGENTS.md) 交 Windows 主检出，未擅自分配编号。

## 6. 来源快照

规划前用 Git 核对本机 14 个独立仓默认分支与远端。原 12 个一致，auto-os 由 4ac5114 快进到 cddc39e，auto-notes 由 9103cbd 快进到 d58f3bc。表内只列本轮编写计划所用的源码基线，后续文档提交单独记录。auto-web 的未跟踪 pnpm-lock.yaml 没有参与核对。历史专树、未初始化子模块和发行仓的 Windows 工作目录不在 14 个主检出的统计内。

| 仓 | 规划基线 | 仓 | 规划基线 |
|---|---|---|---|
| auto-lang | 00145dec1b | auto-ui | 8d42e2d4df |
| auto-os | cddc39e38b | auto-man | 664b9adc64 |
| auto-notes | d58f3bcb68 | auto-term | 0c649c08ad |
| auto-explorer | 9324b65a04 | auto-os-config | ffb8f9ba9e |
| auto-launcher | 326fd8b3b6 | auto-get | 0b49579e97 |
| auto-down | 48cd962fbd | auto-shell | e7420b4a50 |
| auto-ai | f1cac46ac7 | auto-web | 10db13179a |

版本对齐只说明独立仓的主分支身份。AutoOS 的 gitlink 和已验版本仍要单独对账。更新时先核实际计划状态、原始回执及候选身份，再更新本表和两份路线图。
