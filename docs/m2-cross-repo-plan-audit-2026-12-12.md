# v0.6 M2 跨仓计划盘点 · 2026-12-12

> **2026-12-13 更新** 本页为 12 月 12 日历史快照。下文的 5 份前置、剩余步数、1337 r2 与双平台签收条件均已过期，保留当日统计和失败记录供追溯。现行顺序见 [M2 Windows 签收](roadmap-v0.6.md#v06-m2-tag-gate)，当前状态见[跨仓清单](v06-plan-impact-2026-12-13.md)。
>
> **2026-12-13 PLAN-1351 清理**：“已失效待关闭”四项与 auto-os 081 已处置：UI-039 删除重复草稿，UI-068 的 T08 记为被 PLAN-069 接替后归档，UI-155 补复审归档，AGE-020 按差量结案（指向旧根 `ag-examples` 的现役引用已改到 `age-examples`），OS-081 的归档簿记已落库。链接已跟随归档路径。
>
> 1324 与 UI-180 已归档。1336 r4 前段主要修复落主并冻结 Windows 基线后执行 1337 r3，再由 1336 签收。OS-062 与发行仓 001 已按收窄范围归档，Linux 和安装态交 [M3](roadmap-v0.6.md#v06-m3) 另立计划。

## 2026-12-12 盘点原文

**当日建议先收口 5 份现有计划的 M2 交付，再决定联合标签。** 按[路线图](roadmap-v0.6.md#v06-m2-tag-gate)和 [1336 AC-01～05](plans/archive/1336-m2-retirement-tail-and-joint-acceptance.md)筛选。测试治理[新草案 1337](plans/archive/1337-m2-test-discovery-and-regression-closure.md)已修订为 r2，暂缓启动。各线先验收自身改动，主要功能落主后执行 1337，交回 1336 做最终联合签收。当前不满足打标条件。

| 建议归类 | 原有计划 | 含新增草案 | 处理原则 |
|---|---:|---:|---|
| M2 必须完成 | 5 | 6 | 签收承诺范围和直接前置，逐项核对实际落主版本 |
| M3 承接 | 10 | 10 | Linux 应用、发行与安装候选，开工前按发行清单确定取舍 |
| 独立并行 | 34 | 34 | 按原依赖和授权推进，保留暂停项。ROS2 仍是正式 v0.6 要求 |
| 已失效待关闭 | 4 | 4 | 旧入口、旧基线或重复记录，须核实未交义务后再关闭 |
| 合计 | **53** | **54** | 只统计带执行状态的根目录编号计划。旧格式和状态冲突另列 |

## 1. 剩余工作与执行顺序

按文档计数，1324 余 3 步、UI-180 余 4 步、OS-062 余 9 步、发行版 001 余 5 步、1336 余 5 步，共 **26 步**。OS-062 采用开发树 4/13，若只读主检出则为 30 步。1337 r2 另有 10 步，合计 36 步。步骤含相互交接、已做待验、独立复审与归档，工时不能按步数推算。按以下依赖排期。

| 顺序与责任 | 已有依据 | 关闭条件 |
|---|---|---|
| 先行 · 1336 T-01 / AC-01 | 22 份旧依赖清单最近明确进度 12/22。此后 UI 外部消费者编译探针 24/24，RCPT-ID 和 RCPT-ID-F 仍缺同版材料。 | 按文件核余下最多 10 份的状态，不推断 10 份全失败。补 distribution、792、switch-drill 收据，核现役解析、构建、业务与负控。`cargo t web-delivery-controls generated-delivery-controls` 加 `scripts/web-four-repository.py`，核 `lang-web-e2e` 及四仓子项终态。 |
| 当前 · 各仓自验 | 历史定向实跑 2,203/2,211，另有视频组合编译失败。部分修复已见于开发分支。 | 各仓继续验证自己的修复并记录版本，1336 可提前定位三端失败。 |
| Windows · UI-180 → 1324 → AC-02/04 | v8 的 25 个 gitlink 对应 29/29 入口启动及关闭。[1328](plans/archive/1328-a2r-module-size-and-compile-time.md) 的另一冻结候选为 19/28 A2R 首帧。AutoShell 基本业务已由 1336 T-02 接收。 | UI-180 锁工具摘要，补两个 host-gallery，核 40 demo + 29 app + 2 gallery、28 App 双路线对账。1324 用正式安装候选核 os-config 两条后端、逐 App 业务、持久化、失败恢复、重开与进程回收。复核 AutoShell 入口与负控。首屏和业务分开计。 |
| Linux · OS-062 → AC-04 | 1336 安装态记录有独立窗 Counter 点击、Notes 中文保存及重开。锁释放后原草稿一次重试已写入 revision 5，RQ 重开可见。RQ Counter 鼠标已验，键盘未激活，RQ Notes 拼音仍按英文输入。 | 在专用 NixOS/COSMIC Wayland 环境补 Tab/Enter/Space、IME 组合提交、emoji、字体和窗口尺寸。按 Counter/Notes × independent/RQ 四格核真实 ELF、宿主身份、共宿主隔离、故障回收、干净安装和重装后数据。分项成功不能签整格。 |
| 发行 · distro-001 → AC-04 | 1336 已实测空盘安装、脱离 ISO 硬盘启动、更新、运行中回退及启动菜单回退。001 自身进度仍在 T-06。 | 对照介质、锁、应用和系统代际接收已有记录，补取消、受控失败、目标隔离、构建失败保留产物、安装说明与清单。最终同版整合 062 和声明支持的应用。 |
| 主要功能落主后 · [1337 r2](plans/archive/1337-m2-test-discovery-and-regression-closure.md#corpus-baseline) | 716 个语言用例中四路均启用 504 个，另有 142 个部分启用、70 个仅旧 VM。 | 核 UI 历史失败、特征组合、漏注册和批量回归，逐项对账 70 个继承项、48 个 AC 具名跳过、27 个诊断差异和 2 个所有权分歧。原始集合有交集，按用例和后端记账。非承诺扩展交 [M3-A](roadmap-v0.6.md#m3-a-coverage)。 |
| 接收 1337 并冻结后 · 1336 T-03 / AC-03 | [1068 矩阵](specs/ace-migration/m2-three-backend-parity.md)给出必做集合。[三组分轮通过记录](plans/archive/1336-m2-retirement-tail-and-joint-acceptance.md#parity-receipts)须核对最终候选。 | `cargo t case-av-language-parity case-ac-language-parity case-a2r-language-parity`，加适用 `case-ac-native`、`ace-native`、`ace-a2x` 与实际宿主。用同源输入、独立预期核 AV、真实 AC/A2R 的语言、标准库、FFI、异步取消、AGE 状态和恢复。 |
| 汇合 · 1336 T-04～06 / AC-04～05 | [批量台账](plans/.last-batch-regression.json)只覆盖 1255、`3f9a9926f3`，32 通过、2 失败、2 不适用。已有 `v0.6-ACE-M2` 对应 `58a1046b52`。 | AV 承诺矩阵全过后移除 `-r vm`。A2R `-r rs` 生成、冷编译、实窗与业务全过后移除 `-r rust`。分别核帮助、旧选项拒绝、新入口。最终主检出单实例 `cargo t all` 与 UI/Man/OS/App 各仓验证，复核子项、落主、安装物和版本清单。独立复审后方可建立并回读 `v0.6-M2`。 |

**版本交接。** 盘点时 1324 Windows 开发树为 Lang `dc6dedd2b2`、UI `a39f20feb7`、Man `859715e44a`、Web `2fdcb7aaef`、OS `b3b56baddb`。OS 已将 Notes 从 `938760e` 升至 `78d2b4a`，已有验收 3/3 和存储 83/83，需补正式注册入口及最终安装候选。1336 开发树为 Lang `7a4ea84217`、UI `7669b3f3bf`、Man `afbc917636`、Shell `cd0d3a27c4`、distro `ebdd8bef21`。OS-062 树为 `170c708b27`。这些是本地树的 HEAD，未提交变更与采用版本须另核。1325、1327～1329、OS-096、UI-181～185 和 AGE 031 已归档，只核版本及受影响消费结果。

**执行边界。** 一项独立计划若实际影响已发布入口，立即将相关缺陷、缺证与修复提交挂回 1324 或 1336，保留原计划其余范围。测试按原平台、ignore 和特征执行，未跑不算通过。Windows 不跑 Linux/WSL。AutoGraphics 全量另排单实例时段，ACE 正式性能档按 `cargo t ace-perf` 独立记录。仅当输入、版本、环境、判据相符才复用证据。

## 2. 逐项分类

按仓名和计划号唯一计数。状态和进度保留盘点时本地主检出文件头，后续归档只更新链接和备注，＊ 表示未跟踪（10 份），△ 表示本地修改（2 份）。表内分类与排期是建议，未更改任何原计划状态。M3 候选不自动加入发行承诺，暂停或只获规划授权的项目保持原限制。

### M2 必须完成（5）

| 仓 / 计划 | 主检出状态 | 交付边界与下一步 |
|---|---|---|
| [auto-lang 1324](plans/archive/1324-m2-windows-app-acceptance.md) Windows 应用验收 | executing 3/6 | T-04 核正式安装及逐项业务，T-05 独立复审，T-06 对账落主，向 1336 交付。 |
| [auto-ui 180](../../auto-ui/docs/plans/archive/180-av-71-gallery-and-dual-lane-reverification.md) AV 画廊与双路线复验 | drafting 0/4 | T-01～04 锁版本、71 个 AV 入口、28 App 的 A2R 对账及交接。1324 接收适用实窗，业务另验。 |
| [auto-os 062](../../auto-os/docs/plans/archive/062-linux-native-rqhost-admission.md) Linux 原生和 RQHost | drafting 0/13 △ | 开发树 codex/plan-062-dev executing 4/13。T-05～13 含四格、共宿主、安装、回归、复审与落主。 |
| [auto-os-distro 001](https://github.com/auto-stack/auto-os-distro/blob/main/docs/plans/archive/001-nixos-cosmic-iso.md) NixOS + COSMIC 安装介质 | executing 5/10 | T-06～10 接收 1336 实测差量，补失败演练、安装说明与清单，完成复审归档。 |
| [auto-lang 1336](plans/archive/1336-m2-retirement-tail-and-joint-acceptance.md) 退役尾项与联合签收 | executing 1/6 | T-02 基本业务已接收。T-01 继续核夹具。T-03 先探测，接 1337 后完成同源复验，再汇合平台、复审与标签。 |

### M3 承接（10）

| 仓 / 计划 | 主检出状态 | 交付边界与下一步 |
|---|---|---|
| [auto-os 088](../../auto-os/docs/plans/088-autonix-software-baseline.md) Autonix 默认软件清单 | drafting 0/9 | M3-D 先定 S0 版本、包与清单，交 Man 006。M2 仍核当前 ISO 所声明内容。 |
| [auto-man 006](../../auto-man/docs/plans/006-install-cli-and-nix-provider.md) 安装 CLI 与 Nix | executing 2/9 | M3-D 复用已复核的共享任务接口，接 OS-088，补 Nix 真实用户事务与发布。 |
| [auto-man 007](../../auto-man/docs/plans/007-install-app-and-featurepack.md) Install 应用与 FeaturePack | executing 0/9 | M3-C/D 接 006 公共契约，图形入口依赖 OS-062 准入。 |
| [auto-pacs 001](../../auto-pacs/docs/plans/001-official-artifact-index.md) 官方制品索引 | executing 2/5 | M3-D 候选。交付签名索引、真实发布与异常样本，供 002/003 消费。 |
| [auto-pacs 002](../../auto-pacs/docs/plans/002-signed-artifact-cli.md) 预编译制品安装 | executing 0/5 | M3-D 候选。接 001 和 Man 安装服务，核安装、更新、回退。 |
| [auto-pacs 003](../../auto-pacs/docs/plans/003-auto-pacs-web-catalog.md) 制品目录网站 | executing 1/4 | M3-D 配套候选。接 001/002 实包与元数据，对账列表、搜索、详情。 |
| [auto-launcher 001](../../auto-launcher/docs/plans/001-query-provider-core.md) 搜索内核 | executing 15/15 | M3-C Launcher 候选。曾获准重开，15/15 和旧摘要冲突，先核 Phase 2 与实机 IME，再定移植差量。 |
| [auto-launcher 003](../../auto-launcher/docs/plans/003-files-plugins-capture.md) 检索、插件与 Notes 捕获 | drafting 0/5 | M3-C 候选。按发行选型复用公共能力，Windows 专属适配保持原范围。 |
| [auto-lookup 001](../../auto-lookup/docs/plans/001-offline-english-chinese-and-classical-lookup.md) 离线查词 | drafting 0/7 | M3-C 可选。先核词库来源、离线包和结构化结果，交 OS-087。 |
| [auto-os 087](../../auto-os/docs/plans/087-system-quick-lookup-featurepack.md) 系统快查 | drafting 0/8 ＊ | M3-C 可选。接 Lookup 001，核双入口、权限、打包和卸载。 |

### 独立并行（34）

| 仓 / 计划 | 主检出状态 | 交付边界与下一步 |
|---|---|---|
| [auto-lang 1004](plans/archive/1004-auto-plan-current-contract-specs.md) 计划与 Specs 联动 | drafting 0/5 | 盘点后已归档，现行技能与模板以归档交付为准。 |
| [auto-lang 1008](plans/archive/1008-ros2-sdk-interface-generation.md) ROS2 接口生成 | drafting 0/6 | 正式 v0.6 专项。冻结接口包及生成类型，供 1010。 |
| [auto-lang 1009](plans/archive/1009-ros2-sdk-runtime-and-task-semantics.md) ROS2 运行时 | drafting 0/6 | 与 1008 并行定义节点、任务、取消和回收边界。 |
| [auto-lang 1010](plans/archive/1010-ros2-sdk-ace-dual-backend-and-tooling.md) ROS2 双端工具 | drafting 0/6 | 接 1008/1009，验 ACE 两端与工程入口。 |
| [auto-lang 1018](plans/1018-ros2-sdk-official-examples-conformance.md) ROS2 官方基础示例 | drafting 0/9 | 接 1010，按真实示例核双端一致性。 |
| [auto-lang 1019](plans/1019-ros2-sdk-turtlesim-tutorial-and-interoperability.md) turtlesim 教程 | drafting 0/8 | 接 1018，验公共 SDK 与互操作。 |
| [auto-lang 1011](plans/1011-ros2-sdk-workflow-and-autoui-console.md) ROS2 工作流与控制台 | drafting 0/6 | 接 1019，核真实工作流及 AutoUI 消费。 |
| [auto-lang 1012](plans/1012-ros2-sdk-autonix-release-and-certification.md) ROS2 发行终验 | drafting 0/6 | 接 1011 和发行环境，计入正式 v0.6 联验。 |
| [auto-ui 191](../../auto-ui/docs/plans/archive/191-age-f1-rally-vehicle-hud-and-audio-runtime.md) AGE F1 引擎 | drafting 0/8 | 与 AGE 049 配套，盘点后已归档。车辆物理、HUD、音频与宿主增强独立验证。 |
| [age-examples 049](../../age-examples/docs/plans/archived/049-age-f1-prism-coast-rally-playable-overhaul.md) AGE F1 示例 | drafting 0/8 | 盘点后已归档。消费 UI-191，按旗舰示例验收。 |
| [auto-ui 167](../../auto-ui/docs/plans/167-rust-component-programmatic-scroll.md) Rust 组件程序化滚动 | drafting 0/2 | 复现 AutoPub G-01，核实际组件宿主，保留既有滚动路径。 |
| [auto-down 088](../../auto-down/docs/plans/088-publishing-long-document-template-profiling.md) 长文档模板性能归因 | drafting 0/2 | 重放 AutoPub 大稿，分段计时，独立处理性能问题。 |
| [auto-pub 001](../../auto-pub/docs/plans/001-native-preview-probe.md) 原生预览探针 | reviewed 5/5 | 已复审，核交付及归档。G-01 由 UI-167 跟进。 |
| [auto-pub 002](../../auto-pub/docs/plans/002-authoring-document-workspace.md) 写作工作区 | in_progress 4/5 | 补 AutoDown 专用语法高亮，沿用已验 IME。 |
| [auto-pub 003](../../auto-pub/docs/plans/003-publishing-session-and-presets.md) 出版会话 | in_progress 4/5 | 补可见页与邻页获取、锚点及版本核对。 |
| [auto-pub 004](../../auto-pub/docs/plans/004-native-paper-preview-and-export.md) 预览与导出 | in_progress 5/6 | 对照已归档 006/007 补安装重开、字体与性能，Linux 单列。 |
| [auto-edit 029](../../auto-edit/docs/plans/029-l1-versioned-review.md) 版本化审阅 | executing 1/7 ＊ | 用户明确暂停。恢复前核原迁移条件与现有编辑器，保持暂停。 |
| [auto-reader 012](../../auto-reader/docs/plans/012-pdf-product-reading-and-page-locators.md) PDF 阅读 | executing 0/8 | 核实际 Rust 接口、定位与标注，已有开发树，按 Reader 自身验收。 |
| [auto-reader 014](../../auto-reader/docs/plans/014-autodown-books-and-card-reading.md) AutoDown 书卡阅读 | drafting 0/5 ＊ | 核 AutoDown 087 交付与内容闭包，独立于现有阅读器验收。 |
| [auto-explorer 007](../../auto-explorer/docs/plans/007-downloads-featurepack.md) 下载入口 | execution_done 2/3 | 待独立复审和交付。M2 已注册入口的行为归 1324。 |
| [auto-get 009](../../auto-get/docs/plans/009-hls-vod-downloads.md) HLS 点播 | execution_done 6/8 | T-07/08 复审、合入并归档，避免将新下载能力加入原 M2 分母。 |
| [auto-get 010](../../auto-get/docs/plans/010-embedded-http-downloads.md) 进程内 HTTP | execution_done 3/4 | T-04 复核两仓提交和库边界。若影响安装候选代理，回交 1324。 |
| [auto-weather 008](../../auto-weather/docs/plans/008-interaction-polish.md) 交互完善 | execution_done 6/6 | 工作阶段结束，尚待单独授权复审与合并，旧 VM 冒烟结果不能抵 ACE 业务验收。 |
| [auto-os 077](../../auto-os/docs/plans/077-autoscape-native-app.md) AutoScape 接入 | reviewed 5/6 ＊ | AC-01～03 已复审，T-06 核本地落地、规范、远端依赖可复现性。M2 实际消费另由 1324 验证。 |
| [auto-os 075](../../auto-os/docs/plans/075-ace-age-single-window-desktop-composition.md) 单窗口共享合成 | drafting 0/6 ＊ | 首验 Windows，复查现有生产路径后补合成差量，Linux RQ 基础准入归 062。 |
| [auto-os 080](../../auto-os/docs/plans/080-windows-desktop-autoinput-direct.md) Windows 直连输入法 | drafting 0/5 | 核编辑焦点、候选代次与断线，Linux IME 由 062 验。 |
| [auto-input 013](../../auto-input/docs/plans/013-windows-candidate-accessibility.md) Windows 候选窗无障碍 | drafting 0/5 | 用户明确延后，保持原状态。 |
| [auto-input 020](../../auto-input/docs/plans/020-windows-offline-stroke-panel.md) 笔画面板 | drafting 0/5 | 新输入能力，实机窗口未排期。 |
| [auto-launcher 002](../../auto-launcher/docs/plans/002-windows-host.md) Windows 应用入口 | drafting 0/5 | 热键、托盘和激活探针独立，Linux 入口另核。 |
| [auto-man 008](../../auto-man/docs/plans/008-install-windows-winget.md) Windows WinGet | executing 2/7 | 对齐 006/007 契约，补真实 WinGet 与版本样本，不阻塞 Linux ISO。 |
| [auto-forge 001](../../auto-forge/docs/plans/001-age-project-and-visual-edit-session.md) AGE 可视编辑 | drafting 0/8 ＊ | 仅规划，先核工程与编辑会话。 |
| [auto-forge 002](../../auto-forge/docs/plans/002-agent-proposals-preview-and-observed-apply.md) Agent 提案 | drafting 0/8 ＊ | 仅规划，接工程会话验证预览与应用。 |
| [auto-forge 003](../../auto-forge/docs/plans/003-app-and-game-av-creation-journeys.md) 应用和游戏 AV 创作 | drafting 0/8 ＊ | 仅规划，验证作者流程与运行入口。 |
| [auto-forge 004](../../auto-forge/docs/plans/004-ac-and-a2r-product-output-integration.md) AC 与 A2R 产物 | drafting 0/10 ＊ | 仅规划，验证产品输出，不代替 1336 同源矩阵。 |

### 已失效待关闭（4）

| 仓 / 计划 | 主检出状态 | 交付边界与下一步 |
|---|---|---|
| [auto-ui 039](../../auto-ui/docs/plans/archived/039-autographics-node3d-queries-and-mixed-markers.md) 3D 查询和混合标记 | drafting 0/10 | 同名归档已为 archived 6/10，正文 T-10 已勾，活动副本 0/10。核任务差异和签收记录后清重复。 |
| [auto-ui 068](../../auto-ui/docs/plans/archived/068-reader-native-async-routing-and-system-accessibility.md) Reader 原生宿主 | executing 8/9 | 重开 T08 指向旧 VM 的 MCP 写值。先查 Reader 009 与现行宿主的输入、状态投影和无障碍反例。仍可复现则交责任仓，阻断当前承诺时回 M2。 |
| [auto-ui 155](../../auto-ui/docs/plans/archive/155-av-startup-screenshot-audit.md) 旧 AV 截图审计 | execution_done 4/4 ＊ | 执行已结束，保留 71 入口记录和 36 个有图目标作 180 历史对照。核交付、复审及归档，勿重跑旧候选。 |
| [age-examples 020](../../age-examples/docs/plans/archived/020-age-examples-repository-rename.md) 内容仓更名 | drafting 0/10 △ | 当前目录及 README 已用 age-examples，草案仍以旧根为起点。核工具、引用和项目路径后结案或改为差量维护，禁止重复搬仓。 |

## 3. 易误计的计划与历史材料

| 来源 | 建议处理与依据 |
|---|---|
| auto-os 081 | HEAD 仍为 execution_done 3/5，工作区删除活动文件并有未跟踪的 [archive/081](../../auto-os/docs/plans/archive/081-auto-get.md)，写明已移交 AutoGet。按已失效待关闭处理，先核迁移与落库。计入 HEAD 差异时另加 1 条，不与现行 Get 009/010 重复。 |
| auto-ui 039、068 和 155 | [039 归档](../../auto-ui/docs/plans/archived/039-autographics-node3d-queries-and-mixed-markers.md)的终态与步骤计数不一致。[Reader 009](../../auto-reader/docs/plans/archived/009-workspace-delivery-and-import-seams-closure.md) 已归档，须核 068 后加的 T08。155 是 180 的历史比较输入，先保全引用。三项已在主表计数。 |
| 无流程头的旧编号计划 | 独立并行待核为 auto-man 002～004（配置接入、测试框架、Ninja）、auto-vscode 001/002（扩展、LSP）。已失效待关闭候选为 auto-man 001（主要任务已交）和 auto-forge-legacy 001～023（旧产品设计、报告和任务混放，逐份对照新仓后保留尚有效要求）。不以未勾框数推定仍在开发。 |
| 指针、跟踪表与早期材料 | Lang 882/883、age-platformer-2d 001 明示迁移。Lang 242 是旧 A2R 差距表，现役断言交 1336 核对。v05-release-closeout、OS 两份 program/能力总表只作索引。auto-code-rs 与 book 各 10 份日期文档、auto-coder 的 plans/ 4 份分析与设计按独立历史材料保留。auto-shell 的 old/、快照、测试夹具、技能和报告不重复统计。 |
| 归档区残留非终态头 | Down 070、Edit 016、Explorer 002、Lang 615/629/630/677/692、Reader 003、Term 022、UI 029/135 共 12 份。归入待核账，按归档与交付记录核状态，不自动重开或计作活动合同。 |

## 4. 范围与复核方式

本地 `D:/autostack` 顶层 59 个 Git 仓和 `E:/AutoOS/src/auto-os-distro` 共 60 个主检出，含主检出共 150 个注册工作树。通过 `git worktree list --porcelain`、`git status --porcelain --untracked-files=all` 核本地文件，并对 103 个未合入当前 HEAD 的本地分支按共同祖先检查新增计划。对照 archive/archived、AutoOS 25 个应用 gitlink 和兄弟仓，旧备份分支、旧工作树副本与同号跨仓分开判断。未拉取远端，未检查其他机器。链接指向工作区路径或发行仓对应文件，未跟踪项在其他检出可能不可见。

**有带状态计划的 18 仓 HEAD**（文档提交前）为 age-examples `13b455ba9c`、auto-down `51331328ce`、auto-edit `b46d85067d`、auto-explorer `62152dea56`、auto-forge `e4feb73da5`、auto-get `e0f88ad0b1`、auto-input `fd8f1bd62e`、auto-lang `7dbc23d2e2`、auto-launcher `92ff75c332`、auto-lookup `dbae980c5c`、auto-man `e7f219c98b`、auto-os `7aa8dc02cb`、auto-pacs `4ff5490858`、auto-pub `0dc413ea2b`、auto-reader `1bd2025e3c`、auto-ui `45c36f5631`、auto-weather `d8952aa7d5`、auto-os-distro `48e7b770be`。

**其余 42 仓**在该口径下没有独立在途计划，仍可能承担其他仓计划的代码或验证。包括 age-platformer-2d、auto-ai、auto-blog、auto-calc、auto-calendar、auto-charts、auto-chat、auto-clock、auto-code-rs、auto-coder、auto-database、auto-forge-legacy、auto-gen、auto-kanban、auto-minesweeper、auto-monitor、auto-music、auto-musk、auto-notes、auto-os-config、auto-paint、auto-parser、auto-photos、auto-scape、auto-shell、auto-skills、auto-solitaire、auto-term、auto-tetris、auto-todo、auto-video、auto-vscode、auto-web、auto-zed、book、daizhigev20、docs、hello、jade-edit、open-economy、readest、skills。

复盘时先重扫 `docs/plans/` 根目录编号 Markdown 和其他旧格式计划位置，逐项核文件头、最近工作记录、开发分支与落主差异，再按 1336 的承诺入口重新判断。此快照仅记录文档与 Git 证据，没有在本次盘点重跑测试、归档原计划或创建标签。
