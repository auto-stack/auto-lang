# v0.6 联合 M1～M13 对在途计划的影响 · 2026-12-13

**核查结论。** 2026-12-13 复核时，17 个仓共有 52 份非终态计划，含 7 份新登记的 ROS2 草案。当时在途的 M2 主线 1336 和 1337 已归档，Windows 以外的 Linux 平台、发行和安装验收交 M3 另立计划。此处登记交接，不改变各仓执行权限。

[版本路线](roadmap-v0.6.md#joint-milestones)负责进度，[Design 78](design/78-v06-aace-and-product-architecture.md)负责架构。[12 月 12 日盘点](m2-cross-repo-plan-audit-2026-12-12.md)是当时的 M2 快照。本表重新按当前文件计数，未把 1324、1008、1009 等已归档交付列回活动队列。旧分组中高级类型、元编程、协程、调度、IPC 依次改为联合 M9～M13。

## 已有交付与范围变更

- **Windows M2** 由 [1324](plans/archive/1324-m2-windows-app-acceptance.md) 和 [UI-180](../../auto-ui/docs/plans/archive/180-av-71-gallery-and-dual-lane-reverification.md) 提供业务、实窗和双轨记录。1336 核对候选版本，首帧、业务和恢复分别验收。
- **Linux M3** [OS-062](../../auto-os/docs/plans/archive/062-linux-native-rqhost-admission.md) 只收 Windows 共享改动，[发行仓 001](https://github.com/auto-stack/auto-os-distro/blob/main/docs/plans/archive/001-nixos-cosmic-iso.md) 只交 ISO 预览。[OS-097](../../auto-os/docs/plans/archive/097-aunix-branding-corrections.md) 保留品牌与安装入口成果。三者均已归档，M3 另立计划重验平台、应用和发行安装。
- **专项输入** [1010](plans/archive/1010-ros2-sdk-ace-dual-backend-and-tooling.md) 提供 SDK 双端工具基线。[UI-201](../../auto-ui/docs/plans/archive/201-age-w2d-2a-sprite-fx-lighting-particles-camera2d-and-paperdoll.md) 和 [AGE-059](../../age-examples/docs/plans/archived/059-age-w2d-2a-lighting-particles-paperdoll-examples-and-windrest-upgrade.md) 提供光影、粒子和帧事件样本。后续按 [Design 78](design/78-v06-aace-and-product-architecture.md#safety-amp) 复核资源与编译服务。
- **W2D-4** UI-207 和 [AGE-065](../../age-examples/docs/plans/archived/065-age-w2d-4-windrest-haven-complete-edition-and-final-gate.md) 已标记 done，分别合入 `7f4c4a27` 与 `68935f5`。M6/M8 可复用三端场景、大地图和退出回收样本，保留原性能判据。

## 逐项处理

下表每份在途计划只出现一次。表中的 M6/M8 样本表示后续复验用途，不能据此把项目列为本次迁移的前置条件。若已影响 M2 承诺，仍按原责任方修复并交 1336。

| 仓与计划 | 处理 | 理由与交接 |
|---|---|---|
| auto-lang [1336](plans/archive/1336-m2-retirement-tail-and-joint-acceptance.md)、[1337](plans/archive/1337-m2-test-discovery-and-regression-closure.md) | M2 Windows 已交付 | 1336 r5 已接收 1324、UI-180 与 1337 r3。Windows 交付清单见[联合复审](reviews/1336-windows-joint.md)。M3-A 接收所有权差异和失败记录。 |
| auto-lang [1339](plans/archive/1339-ros2-sdk-project-bindings.md)、[1340](plans/archive/1340-ros2-sdk-typed-topics.md)、[1341](plans/archive/1341-ros2-sdk-record-conversion.md)、[1342](plans/archive/1342-ros2-sdk-typed-services.md)、[1343](plans/archive/1343-ros2-sdk-typed-actions.md)、[1344](plans/archive/1344-ros2-sdk-payload-ownership.md)、[1345](plans/archive/1345-ros2-sdk-external-interfaces.md) | ROS2 第二阶段已归档 | 工程绑定、类型化端点、记录转换、载荷所有权与外部接口。按[专项路线](design/strategy/ros2-sdk-delivery-roadmap.md)承接 1010，1339～1345 已向 1018 交付仓外接口证据。此链不阻塞 Windows M2。 |
| auto-lang [1338](plans/1338-ace-memory-safety-acceptance.md) | M3-A 输入 | 只验共享层、AV、直接 AC 和相关宿主的 P0/P1。公共语义由 M3-A 另验适用的 A2R。M6 复用外来视图、回调、取消反例，M7 换实现复验。P2 语言设计不随本次扩入。 |
| auto-lang [1018](plans/1018-ros2-sdk-official-examples-conformance.md)、[1019](plans/1019-ros2-sdk-turtlesim-tutorial-and-interoperability.md)、[1011](plans/1011-ros2-sdk-workflow-and-autoui-console.md) | 专项并行 | 1007～1010 已归档。1018 接 1345，随后 1019 核互操作、1011 核工作流，1012 签收专项。M6 取 provider 样本，M8 核 SDK，M13 核 IPC。 |
| auto-lang [1012](plans/1012-ros2-sdk-autonix-release-and-certification.md) | 修订 r4 | 原 §2 以 M2 最终 SDK 为终验输入。改绑实际 AV/A2R 与发行候选，T-04 交出复验清单。若专项先签收，M8/M13 和正式版责任方补验差异。 |
| auto-os [075](../../auto-os/docs/plans/075-ace-age-single-window-desktop-composition.md)、[080](../../auto-os/docs/plans/080-windows-desktop-autoinput-direct.md) | M4～M8 接口 | 桌面合成和输入直连保留 Rust 宿主。把组件编译、事件、输入法、窗口生命周期列入服务盘点与双向调用复验。 |
| auto-ui [167](../../auto-ui/docs/plans/167-rust-component-programmatic-scroll.md) | M4～M8 接口 | 核程序化滚动、事件、回调与宿主边界。 |
| auto-os [088](../../auto-os/docs/plans/088-autonix-software-baseline.md) | M3 发行交接 | 软件清单沿发行依赖推进，M3 和正式版按实际入选产品核对。 |
| auto-forge [001](../../auto-forge/docs/plans/001-age-project-and-visual-edit-session.md)、[002](../../auto-forge/docs/plans/002-agent-proposals-preview-and-observed-apply.md)、[003](../../auto-forge/docs/plans/003-app-and-game-av-creation-journeys.md)、[004](../../auto-forge/docs/plans/004-ac-and-a2r-product-output-integration.md) | M4～M8 接口 | 沿用工程 → 提案 → AV → AC/A2R 的既有顺序。保留中立 Rust 宿主，复核编译请求、会话、资源和生成工程不再绑定原前端。 |
| auto-reader [012](../../auto-reader/docs/plans/012-pdf-product-reading-and-page-locators.md)、[014](../../auto-reader/docs/plans/014-autodown-books-and-card-reading.md) | 按需复验 | 012 中的 use.rs 对照可帮助定位宿主声明与运行授权，014 保留书包与阅读范围。实际采用的后端变更时重验。 |
| auto-man [006](../../auto-man/docs/plans/006-install-cli-and-nix-provider.md)、[007](../../auto-man/docs/plans/007-install-app-and-featurepack.md)、[008](../../auto-man/docs/plans/008-install-windows-winget.md) | M3/M8 消费 | 共享安装、FeaturePack 和 Windows 安装按原平台推进；M8 复核 CLI、生成工程、受管宿主和 SDK 清单。007 内部 M4 不改号。 |

| auto-pacs [001](../../auto-pacs/docs/plans/001-official-artifact-index.md)、[002](../../auto-pacs/docs/plans/002-signed-artifact-cli.md)、[003](../../auto-pacs/docs/plans/003-auto-pacs-web-catalog.md) | 发行交接 | 保留签名、CLI 安装、目录顺序。若分发新 ACE，复核包身份、平台、安装恢复与公开说明。冻结恢复档与普通发行物分开。 |
| auto-launcher [001](../../auto-launcher/docs/plans/001-query-provider-core.md)、[002](../../auto-launcher/docs/plans/002-windows-host.md)、[003](../../auto-launcher/docs/plans/003-files-plugins-capture.md) | 应用候选 | 搜索、Windows 宿主、插件/捕获按原链。001 进度满格仍以状态与实际签收为准，入选版本再验。 |
| auto-lookup [001](../../auto-lookup/docs/plans/001-offline-english-chinese-and-classical-lookup.md) | 应用候选 | 查词服务保留离线数据和包边界，向 OS-087 交接。 |
| auto-os [077](../../auto-os/docs/plans/077-autoscape-native-app.md)、[087](../../auto-os/docs/plans/087-system-quick-lookup-featurepack.md) | 应用候选 | AutoScape 复审与快查集成各循原依赖，应用入选后只复验实际消费链。 |
| auto-input [013](../../auto-input/docs/plans/013-windows-candidate-accessibility.md)、[020](../../auto-input/docs/plans/020-windows-offline-stroke-panel.md) | 应用候选 | 候选窗和笔画面板保持 Windows 范围，若由宿主调用则补入 M8 消费清单。 |
| auto-explorer [007](../../auto-explorer/docs/plans/007-downloads-featurepack.md) | 应用候选 | 按 AutoGet 真实下载链验收，独立于编译器实现语言。 |
| auto-get [009](../../auto-get/docs/plans/009-hls-vod-downloads.md)、[010](../../auto-get/docs/plans/010-embedded-http-downloads.md) | 应用候选 | 下载与安装接入沿原验收。009 的 AAC 指音频格式，排除同名误判。 |
| auto-down [088](../../auto-down/docs/plans/088-publishing-long-document-template-profiling.md) | 独立 | 长文档模板性能保留原输入规模与基准。 |
| auto-edit [029](../../auto-edit/docs/plans/029-l1-versioned-review.md) | 独立 | 文档审阅与历史 v0.1-M4.5 保号。IDE 的引擎接入另归 M5/M8 验收。 |
| auto-pub [001](../../auto-pub/docs/plans/001-native-preview-probe.md)、[002](../../auto-pub/docs/plans/002-authoring-document-workspace.md)、[003](../../auto-pub/docs/plans/003-publishing-session-and-presets.md)、[004](../../auto-pub/docs/plans/004-native-paper-preview-and-export.md) | 独立 | 预览、文档、会话与导出保留原审批与依赖，实际发行时跟踪候选。 |
| auto-weather [008](../../auto-weather/docs/plans/008-interaction-polish.md) | 独立 | 交互修复按原流程复审，应用回归随实际发行清单。 |
| age-examples [020](../../age-examples/docs/plans/020-age-examples-repository-rename.md) | 先核历史 | 更名和旧目录迁移保留原交接记录，避免与现仓路径重复施工。 |
| auto-ui [039](../../auto-ui/docs/plans/archived/039-autographics-node3d-queries-and-mixed-markers.md)、[068](../../auto-ui/docs/plans/archived/068-reader-native-async-routing-and-system-accessibility.md)、[155](../../auto-ui/docs/plans/archive/155-av-startup-screenshot-audit.md) | 先核历史 | 039 核同号归档，068 核 Reader 已交部分与新增项，155 保留为 180 的旧比较输入。不得由状态冲突推断新开发义务。 |

## 核查范围与后续工作

- 复核范围为 D:/autostack 下含独立 .git 目录的主检出及 E:/AutoOS/src/auto-os-distro，共 61 个仓。按仓名和计划号核对 docs/plans 根目录带编号、有状态的 Markdown，包括未提交草案、execution_done 和 reviewed。终态、工作树副本与归档目录不列入在途数。编号和归档路径仅反映核查时点。
- 首轮另查本地分支与工作树。此次刷新以各仓主检出为准，未同步远端、未运行构建测试。各计划的现行状态以其文档与交付记录为准。
- 没有流程头的旧资料、迁移指针和归档状态异常沿用[前次例外清单](m2-cross-repo-plan-audit-2026-12-12.md)，不凭旧勾选框重新立项。AutoROS2 由语言仓专项组织，独立 Rust 库、图形和应用的项目名不等于 RACE 依赖。
- 下一轮先按 M3 形成公共语料和差距表，M4/M5 盘点编译入口与原生依赖，再分别设计 M6 双向互操作、M7 三组件和双路径自举、M8 无 RACE 的产品验收。没有发现可直接代替这三项联合验收的既有计划。本次不取新号，不改变其他仓的执行授权。
