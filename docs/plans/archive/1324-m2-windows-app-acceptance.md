---
plan_id: PLAN-1324
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: m2-windows-app-acceptance
author: []
created_at: 2026-12-10
updated_at: 2026-12-12
plan_revision: 2

# /auto-plan:review 结束时填写：
supersedes_spec_components: [ace-migration/m2-autoui]
new_spec_components: []
touched_goals: [GOAL-009, GOAL-010]             # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: [ace-migration/m2-autoui]                   # 受影响的 specs 路径，如 [auto-lang/vm]
current_step: 6
total_steps: 6
---

# [PLAN-1324] Windows M2 应用逐项补验与 os-config 后端收口

## 0. 变更摘要

2026-12-10 r1。承接 PLAN-1320 物理删码后的 Windows 产品验收差额，落实 AutoUI PLAN-172 的 `os-config` 交接，并将 AutoEdit 和 013 AddTodo 的专项收据纳入同一 Windows 候选。当前开展 T-01 候选与验收矩阵冻结。

2026-12-11 r2。用户批准以已验证的 013 Todo R6 作为恢复基线 A。修订 T-03 的 013 恢复包身份，保留历史交付证据和其余验收范围。

## 1. 目标

以删除旧链后的同一组 Windows 候选，逐一验收原支持的生产入口、安装载荷和 App 业务，交出 `V06-ACE-04` 的 Windows 产品补验清单。在正式安装包内修复并验收 os-config 真实后端，并按原合同关闭 `D-1015-UI-ADD`。AutoEdit 的 ACE/A2R 宿主实现由 PLAN-1323 负责，本计划消费其合入版本做产品复验。

## 2. 架构方案

复用正式 ACE AV/A2R/A2TS、AutoUI/AGE 及产品已有的原生宿主和部署拓扑。配置中心从 `auto/pac.at` 跟随当前 `back` 声明与发行配置，验证 `auto/src/front` → 正式 ACE host call 或已批准的原生桥 → 应用后端 → 实际配置。失配和错误按原契约返回，旧执行或生成链不可作为回退。

## 3. 技术栈

Windows 正式 AutoMan SDK/安装包，ACE AV/A2R/A2TS，AutoUI/AGE，OS 桌面及 RQ 宿主，Auto 源与 Cargo 生成/原生后端。执行时从固定提交的仓内 runner、manifest 和安装说明提取命令与断言。

## 4. 需求分析与背景调查

- [全局总览](../../specs/overview.md)、[Design 55 §16.4a](../../design/55-ace-m2-complete-language-and-product-replacement.md#windows-m2-retirement-followup)、[v0.6-M2 关口](../../roadmap-v0.6.md#v06-m2-tag-gate)与 [OS-064 §5–7](../../../../auto-os/docs/plans/archive/064-ace-desktop-and-app-migration-batches.md#单app批次) 确定继承范围。`V06-ACE-04` 仍按 PLAN-959/1274/1275 的实际入口分母对账。[1274](1274-windows-ace-cli-legacy-retirement.md) · [1275](1275-windows-ace-ui-vue-retirement.md)
- PLAN-1320 验过语言和下游构建、AutoShell 包以及 Man/Web 安装。AutoUI 159 的历史 App 截图为 27/29，172 为 40/40 demo 且 os-config 报 404。172 记载转交 AutoOS 173，本次在 AutoOS 活跃计划、归档和工作树均未找到对应合同，实际交接记在本计划 T-02。AutoUI 155 的复审按原计划进行，可复用同身份、同断言的证据。[1320](1320-autoui-ace-frontend-and-core-deletion.md#验证记录) · [AutoUI 159](../../../../auto-ui/docs/plans/archived/159-av-full-matrix-reverification-and-diff.md) · [AutoUI 172](../../../../auto-ui/docs/plans/archived/172-av-backend-and-40-demos-closure.md#2-验收结果)
- AutoEdit 在 1322 的真实 merged A2R 启动到 `auto.widget.editor.set-text.v1` 准入失败。1323 已合入，完成编辑器宿主、A2PY 目录回归和 AutoEdit merged 原生窗口复验。`auto-edit` 与 OS-064 A10 `jade-edit` 有独立源仓和 manifest，分别出收据。[1323](1323-a2r-editor-host-and-a2py-catalog.md) · [AutoEdit A2R 路线](../../../../auto-edit/docs/designs/005-ace-a2r-rs-route.md)
- 本次授权涵盖路线图与计划登记。1321/1322/1323 由各自工作树交付，1324 使用独立同组工作树。1324 预期触面为 `auto-os-config`、产品归口 `auto-os`、`auto-ui` 及相应 App 源 owner。共享编译器或宿主的新缺口由所属计划交付后复验，避免与在途计划同时写同一触面。
- 2026-12-10 用户授权按本路线实施。候选准备对账 AutoOS `1cd91db` 的 `apps.manifest`，Git blob `b5ee6907537a12e79d81e3c94835ac411cc7db71`，共 29 个 active（28 ACE、1 native）。AutoOS PLAN-095 已补其中 28 个 ACE 入口的 A2R 首帧审计，6 通过，22 诊断（后端 7、A2R 降阶 7、生成 Rust 编译 5、源准入 3）。T-01 将这些诊断逐项映射到实际默认入口与原支持格，复用同身份、同断言的数据，并登记 native AutoScape 与独立 AutoEdit 的实际业务验证。统一指定 A2R 的首帧结果记录在该模式下，适用性由原产品合同和发行 manifest 决定。正式候选需再次固定发布 pins、运行命令和完整业务 oracle。[OS-095](../../../../auto-os/docs/plans/archive/095-ace-candidate-a2r-audit.md)

## 5. 详细设计

### 候选、应用分母与逐项收据

从 OS-064 **A01–A30**、959/1274/1275 受支持消费者和实际发行 manifest 建出唯一的逐格清单。每行按 App/消费者 ID、入口、支持模式和部署拓扑标识。对账 AutoUI 159 的 29 个截图项，另登记 `auto-edit` 与产品 manifest 发现的支持入口，记录映射、去重或原合同明确的非适用理由。OS-064 收口时登记 29 个 active App，A01 独立 Kanban 已退役，迁移验证按 A13 的真实 AutoTodo 入口执行。`jade-edit`、`auto-edit` 独立成行，共享宿主与 Gallery 容器按 OS-064 ASSEMBLY 单列。AutoShell 的 CLI、默认会话、worker、HTTP server 和 GUI/AutoAI 真实调用按 1274 原合同单列。保持 987 已裁定的延期范围。[OS-092](../../../../auto-os/docs/plans/archive/092-autotodo-assembly-and-kanban-retirement.md#7-验收标准)

每格先在隔离数据与无旧源码/旧 SDK 的消费环境中从锁定源清洁生成并构建，随后从正式安装产物经默认入口冷启。记录各仓和 gitlink SHA、源/锁文件/安装产物 SHA-256、生成器和实际引擎/provider、拓扑、公开命令、fixture、预期及实际值、退出状态。运行表内业务、坏输入或失败恢复、适用旧数据重开和关闭回收。保留合约要求的 `default`/`all-features` 构建、嵌入/独立服务/发布形态及具名负控。截图可见首帧单记。二进制、依赖、身份或断言有变化时补做对应格，缺环境记未执行。

AutoOS 桌面 `host/desktop/src/main.rs` 的 `--ace-engine` 默认取 `AUTO_OS_ACE_ENGINE` 或 `ace`，并由 `ace_host.rs` 将最终选定引擎传给 `AUTO_UI_ENGINE`。默认格需走实际安装桌面和注册入口，记录显式引擎参数及环境覆盖是否存在。独立执行工具时以产品 manifest 声明的模式为准。OS-095 的显式 `a2r` 覆盖 `AUTO_UI_ENGINE`，在已承诺的 A2R 格定向重放其诊断。

| OS-064 / 产品 | 通过共同验收后必须观察到的应用行为 |
|---|---|
| A01 Kanban（已退役） | 正式包和真实桌面无需旧独立 App，旧 pin 落到 AutoTodo 看板且重复迁移无重复。原手动卡片、列顺序和 Git 板内容经 A13 读回，迁移失败时保留旧数据。 |
| A02 AutoMusk | 隔离 daemon 能读取计划、改测试记录并重开读回。 |
| A03 Jade Garden | 文章与集合读写正确，后端断开后可重连，关闭释放 daemon。 |
| A04 AutoTerm | 两个 PTY 隔离，中文输入、输出和 resize 成功，关闭回收子进程。 |
| A05 Klondike | 固定牌局的发牌、合法/非法移动、撤销与重启符合牌面和得分基准。 |
| A06 Tetris | 固定序列移动、旋转、消行与键盘焦点正确，关闭停止 tick。 |
| A07 Minesweeper | 固定雷盘的揭开、标记、胜负和重开正确，非法动作保留盘面。 |
| A08 Launcher | 可搜索并启动真实 App，稳定 ID 保持单实例，失败后可重试。 |
| A09 Syslog | 订阅、过滤和滚动正确，断流重连，关闭取消订阅。 |
| A10 Jade Edit | 打开、编辑、保存和草稿恢复，坏保存保旧文件，多文档隔离。 |
| A11 Calculator | 运算优先级、清除和错误恢复符合原数值基准。 |
| A12 Clock | 计时启动、暂停、恢复正确，关闭释放 timer。 |
| A13 Todo | 新增、修改、勾选、删除、筛选和旧任务重开。另对正式生成的 Rust 交付按 A→B→恢复 A 各输入唯一 marker，提交后列表 +1，勾选状态可读回。源/生成器修复保组件与 Store 隔离，触及公共链时补对应 AV/Vue。 |
| A14 Weather | 地点查询成功，真实 HTTP 失败可重试，迟到响应不覆盖新请求。 |
| A15 Notes | 编辑、搜索、保存和重开，旧便笺可读，坏写保旧。按候选身份复核 1273 的 `--source` 真实 handler。 |
| A16 Calendar | 跨月与闰日正确，事件增改删在重开后保持。 |
| A17 Chat | 双会话消息与旧历史正确，断线重连，关闭后的迟到消息不污染状态。 |
| A18 Book Reader | EPUB 加载、翻页、目录和批注重开正确，坏书恢复。 |
| A19 RealWorld | 真实文章读写、转义和适用的评论，失败事务与会话按原契约处理。 |
| A20 Video Player | 真实媒体播放、暂停、seek、结束正常，关闭释放解码和音频。 |
| A21 Music Player | 播放、暂停、切曲、seek、列表恢复和音频资源清理。 |
| A22 Photo Gallery | 目录图片加载、切换和缩放，坏图恢复，旧主题数据可读。 |
| A23 Paint | 绘制、撤销、保存和重开通过像素基准，坏保存保旧。 |
| A24 System Monitor | 真实采样与图表刷新，两实例隔离，关闭停止采样。 |
| A25 Database | 隔离库 schema、查询和事务正确，坏 SQL 回滚，旧连接配置可读。 |
| A26 File Manager | 在隔离目录列举、复制、移动和重命名，拒绝权限时保留源文件。 |
| A27 Charts | 装载原数据、切换系列、绘图与导出，坏数据有恢复。 |
| A28 os-config | 从真实桌面入口加载模块和分组、读写主题与策略、重开读回。合法 `modulesCount` 返回有数据的准确计数且侧栏相符。非法数据/值受控拒绝，盘面保旧，重启后仍可读。覆盖发行声明的本地/外置后端配置。 |
| A29 AutoScape | 稳定 ID 注册入 RQ，Gallery 可见且可交互，关闭回收，独立窗可启动。从真实 App 身份完成下载交接，越权拒绝。 |
| A30 AutoGet | 下载中心冷启，双消费者共享一个 `downloads.fpack/1`，重开读回任务与回执，错误主体被拒绝。 |
| AutoEdit | 接收 1323 的正式宿主路径，验证 ACE/AV 原用法和 ACE/A2R 的 merged 及发行声明支持的 split。确认 `set-text` 实际更新编辑缓冲区。打开文件、加载文件树、切换文档、编辑保存和重开读回。坏路径或不带能力的请求受控拒绝，原内容保留，关闭清理后端。 |

### T-01 · 首轮候选与验收矩阵

Windows 候选源码身份如下。安装包验证阶段按实际构建收据复核这些提交及产品修复产生的新身份。路径依赖取专用组中的同级工作树。安装根、配置、业务样本以及临时日志统一进入本计划暂存目录。

| 仓库 | Git 提交 | Cargo.lock SHA-256 |
|---|---|---|
| auto-lang | `ae2b31e2e0cc6ef953123110d16d97a27251fb17` | `84d357e9f286e69fda7f7330f30a1371c8470b2bbdc08ea878a57fe3b781860d` |
| auto-ui | `4a6de6674979fc9f5c8cf259e94499d98577af6f` | `05acc2bf4e38846fd18957b8c14488b99c2778a17f8ef9beb832c34ad4b74235` |
| auto-man | `43dacdec10643a3d8dce41a108c0ac9e95406a54` | `0172789a1e997d20ee31995c9a244778d4dcb3c53ef0534aa318af8294031929` |
| auto-web | `60ff12fbaaf1d86a3855f9db62eefcee2edc7c64` | `476a0cdf75d2cb9ee822f6918fdba9a1a614686d68e128aca99354b257e63365` |
| auto-down | `6cdc26304a4c5273a33fe8ab7b13cd5729fd8207` | 该仓根无锁文件 |
| auto-os | `1945bd6eb39ec9f660ea7be2990e4b33753d636b` | `8b75f2648449693e883938bac1978a07b6bf14c510085c3dfcad45157dfe927d` |
| auto-edit | `b46d85067da3876da9e35bf364d0ec35812f61cc` | 该仓根无锁文件 |

AutoOS 发行目录 `apps.manifest` blob 为 `b5ee6907537a12e79d81e3c94835ac411cc7db71`，SHA-256 `9c4e0f8eb7805bc6c5863edca6b7ca0c786a873a06db06ef4b1c597ee07b8be8`，29 个 active 中 28 个 ACE、1 个 native。OS-064 A01 以正式桌面的旧 pin 迁移和 A13 业务读回验收。独立 AutoEdit 另列，得到 31 个产品行。另把 959/1274/1275 的 13 个 CLI、生成、SDK、服务及桌面组合入口作为独立收据点处理。业务判据逐项取 §5 首表与 OS-064 的原始输入。关联收据 `t01-scope.json` 的 SHA-256 为 `233075c94d2eb75cd898cde8719347c7e33aeab431b327a98611c61cc18a5bc9`。

| 产品 ID | 发行登记 | 候选源码 | OS-095 历史显式 A2R 首帧 |
|---|---|---|---|
| A01 · kanban | 经 A13 迁移 | A13 实际包 | 不适用 |
| A02 · auto-musk | `../auto-musk/front/ace` | `ff1c8a465592` | ace/av-backend |
| A03 · jade-garden | `../auto-down/jade-garden/front/ace` | `6cdc26304a4c` | ace/av-backend |
| A04 · auto-term | `apps/auto-term/app` | `241073d2ff1e` | ace/av-backend |
| A05 · 037-klondike | `apps/auto-solitaire` | `6d545f420f90` | source |
| A06 · 036-tetris | `apps/auto-tetris` | `e1629d545731` | ace/av-backend |
| A07 · 038-minesweeper | `apps/auto-minesweeper` | `d73328bc766e` | pass |
| A08 · 028-launcher | `apps/auto-launcher` | `92ff75c33267` | rustc |
| A09 · 039-syslog | `apps/auto-syslog` | `1945bd6eb39e` | pass |
| A10 · jade-edit | `../jade-edit` | `52fc8fdee6ef` | a2r |
| A11 · 011-calculator | `apps/auto-calc` | `685888623f67` | pass |
| A12 · 012-clock | `apps/auto-clock` | `bb8684d01ce4` | pass |
| A13 · 013-todo | `apps/auto-todo` | `239b3a6addb9` | ace/av-backend |
| A14 · 014-weather | `apps/auto-weather` | `d8952aa7d51c` | a2r |
| A15 · 015-notes | `apps/auto-notes` | `99840140def5` | source |
| A16 · 016-calendar | `apps/auto-calendar` | `27318d5e8206` | a2r |
| A17 · 017-chat | `apps/auto-chat` | `3b433f53ff95` | a2r |
| A18 · 018-book-reader | `apps/auto-reader` | `e47132904cbf` | source |
| A19 · 023-realworld | `apps/auto-blog` | `bb0b5915f86a` | a2r |
| A20 · 030-video-player | `apps/auto-video` | `d42318bb279f` | rustc |
| A21 · 020-music-player | `apps/auto-music` | `60aa1a244a31` | pass |
| A22 · 029-photo-gallery | `apps/auto-photos` | `d9b0b96bb616` | rustc |
| A23 · 031-paint | `apps/auto-paint` | `bea698c920bb` | ace/av-backend |
| A24 · 025-sys-monitor | `apps/auto-monitor` | `5b3a43c1a439` | pass |
| A25 · 026-database | `apps/auto-database` | `4074075c2d21` | rustc |
| A26 · 027-file-manager | `apps/auto-explorer` | `62152dea5630` | a2r |
| A27 · 024-charts | `apps/auto-charts` | `e68bd2055ee0` | a2r |
| A28 · os-config | `apps/auto-os-config/auto` | `2e1b8cda10a6` | ace/av-backend |
| A29 · auto-scape | `apps/auto-scape` | `33fb87aba83d` | 未纳入 28 个 ACE 入口 |
| A30 · auto-get | `apps/auto-get` | `ec841ef89c47` | rustc |
| AutoEdit · auto-edit | `specs/auto-edit` | `b46d85067da3` | 1323 已验 merged 首窗 |

首轮命令按实际产品入口配置。Windows SDK 从各仓正式安装脚本装入专用根，按清单校验后运行。AutoOS 首先通过安装的 `ui-desktop.exe` 和发行注册进入应用。OS-095 28 项首帧结果只用于定向复现，当前候选的正式业务均待跑。

- AutoEdit AV merged/split 使用安装后的 `auto.exe run -r av` 和 `auto.exe run -r av --no-merge`。ACE/A2R 当前公开 Iced 入口为 `auto.exe run -r iced`。按已承诺的拓扑分别配置 `AUTO_UI_BACK_TOPOLOGY=merged` 或 `split`，并回读实际路由与进程身份。
- AutoEdit 使用隔离项目树与配置。实际打开两个不同内容的文件，确认文件树、切换、正文修改、保存后的磁盘字节和重开读回。坏路径与能力拒绝使原始字节保持。关闭前后回读后端活动和资源归属。
- 013 AddTodo 使用原真实源、公开 AutoMan Rust 生成调用和实际 A→B→还原 A 交付操作。A 固定为经正式 `rs-route-r6-1324` SDK 生成并锁定构建的 `todo-delivery/rs-route-installed-r6-1324`，其可执行文件及清单 SHA-256 分别为 `124f225e4f92647cfc83cd4b5e712885e11386300e2b59e891a809e611274a8b`、`2968c8b578614e887d9c775b91d775bc6d4344c46354e51d4127bd3381bfd97c`。B 为 `todo-delivery/current-b-exact-source-1324`，对应 SHA-256 为 `dfaa6d98291716a2cc2f7172827ba70983b8daaa97131a1e55ec1d9e0d1c2e21`、`9ee010ae3f6194215168a2b7aa85c20e5c4b07507f4747a57add75e6dff6a349`。每次均独立启动，使用唯一 marker 经 UI 输入、提交、列表恰增一条，勾选并从 Completed 读回。B 缺资源时应拒绝切换且 A 继续可用，恢复后校验 A 整包身份不变。096 产品源码供料继续单独记录。
- A28 首次定向重放受检后端源与 `modulesCount`。先依据 096 的供料记录区分语法、API 注册和完整产品派发，再完成本计划的安装后读写和真实 UI 检查。

### os-config 专项

T-02 先用 `auto/pac.at`、`auto/src/front/modules_store.at`、`auto/src/back/api.at`、`auto-os-config-back/api.at` 和实际 dispatch 日志重建后端来源表。把已声明、实际调用、已注册、发行装入逐个对账。AutoUI 172 的 17/54 与 `modulesCount` 404 是复现起点，实际分母以该候选为准。按产品既有 API 语义补齐正式 ACE/原生派发、真正缺失的注册和装包。用含多模块、多分组的已知配置验证准确计数和分组映射，再走实际 UI 读写。另用坏配置和缺后端验证受控失败与错误诊断。

前置静态核对 `auto-os-config@2e1b8cd`。模块侧栏的 `modules_store.at` 从 `back.api` 导入 11 个符号，外置契约均声明。`auto-os-config-back/src/lib.rs` 的 17 个注册只覆盖其中的 `fetchModulesRaw`，`modulesCount`、`moduleAt`、`groupCount`、`groupAt`、`groupMemberCount`、`groupMemberAt`、`standaloneCount`、`standaloneAt`、`groupOfModule`、`getHash` 共十项依赖其他派发路径。先查实当前候选的可用路径和实际调用，再决定注册与源码归口。此记录是源码对账，T-02 的正式装包和实际业务仍待验证。

OS-095 首帧审计在 `auto-os@f7d226d`、`auto-os-config@2e1b8cd` 的 merged 后端出现更早的阻断。`auto/src/back/api.at:449` 的 `selectOptionsOf(spec any, ...)` 被当前 ACE 前门作 `source.syntax` 拒绝，原诊断为 `expected parameter name, found spec`。T-02 先在支持的 ACE 后端路径清洁生成、验证源契约和参数类型，越过语法首错后继续核对上述十项派发和实际业务。

### 规范增量

本计划沿用 OS-064/1275 的支持范围、业务和安全合同。修复恢复既有能力。若证实必须变更公开合同，由所属仓先记录实际旧/新行为、适用入口和验收，独立复核后同步对应 Spec。

- **SD-01（AC-03）**。独立复审及交付时更新 [RC-UI-01](../reports/split-refactor-recovery-objects.md#rc-ui-01ui独立交付包) 的 013 M2 恢复身份，并同步 [D-1015-UI-ADD](../KNOWN-DEBT-AND-RISKS.md#d-1015-ui-add--013静态生成addtodo输入未同步2026-11-12m2-autoui修复项开放) 的关闭证据。旧合同为历史对象 A（L-C/U-C 及 M-BASE），其已知 AddTodo 故障保留在 1015 与历史清单。r2 的 013 M2 正式恢复对象为上文固定的 R6，三个阶段的业务、包验证和故障保全判据保持。002 Counter 和已经签收的 M1 历史证据继续适用原合同。

## 6. 测试设计

| 用例 | 入口与判据 | 对应 |
|---|---|---|
| V-01 | 清空生成缓存，用正式安装入口在隔离目录启动每行的支持模式。检查源码、锁、发布产物和执行身份，实际业务及关闭符合上表。显式旧引擎请求受控拒绝；缺新工具或错包身份与旧链拒绝可区分。 | AC-01、AC-04 |
| V-02 | os-config 的模块列表经真实 UI 和后端派发。固定非空模块集的侧栏、分组、计数一致。写主题/策略后重开读回，坏配置/非法值和后端缺失产生受控失败。 | AC-02 |
| V-03 | AutoEdit 实际工具/包完成编辑与读回，覆盖宿主派发和权限负控。013 使用固定 R6 A、候选 B 和恢复 A，从隔离安装路径验证独立输入、列表增量和勾选，并验证缺资源拒绝切换和 A 整包身份。 | AC-03 |
| V-04 | 在发布候选中复核确认过的所有行、适用 `default`/`all-features` 构建、真实安装/重装和历史版本恢复。确认旧路径恢复仅使用隔离的旧版本产物。独立使用原入口重放缺证、修复与身份变化的格。 | AC-04、AC-05 |

T-01 范围已冻结。V-02 与 V-03 的定向重放和正式同源收据见 §9。实际命令与选定固定组按 T-01/T-04 的触面登记，ACE 共享路径变更明确补 `cargo t ace-a2x` 或其实际涉及的组和真实消费者验证。主检出单实例 `cargo t all` 归 M2 批量回归关口，本计划提交可复用的 Windows 候选身份。

## 7. 验收标准

- **AC-01（work）**：OS-064 A01–A30、额外产品和原支持消费者均有入口与业务结果，逐格记录 PASS、原合同适用性或阻断，`jade-edit` 和 `auto-edit` 独立核销。
- **AC-02（work）**：os-config 实际装包及正式派发满足 V-02，修复后的注册、产物和 UI 读写收据同源；原合同要求的每种后端部署形态过关。
- **AC-03（work）**：1323 交付后的 AutoEdit 产品验证和 013 AddTodo 的 R6 A→B→恢复 R6 A 全部通过。候选损坏时保持 A，013 债务台账记录关闭依据。
- **AC-04（work/review）**：Windows 正式安装候选满足 V-01/V-04，旧链构建依赖、装包、初始化及调用控制结果满足原 1274/1275 合同。全部适用产品格有证据、无未解红项。
- **AC-05（review/merge）**：独立复核逐格覆盖及候选源/锁/产物身份，核实实际业务断言和负控，向联合签收交可复验的 Windows 清单。

## 8. 执行步骤

- [x] **T-01（work）** 按 OS-064 §5–7、959/1274/1275 及发行 manifest 冻结分母、命令和 oracle，锁定删码后基面与 Windows 产品 owner。验 AC-01。
- [x] **T-02（work，依赖 T-01）** 由 `auto-os-config` 实现并自验正式后端迁移、API 注册和包来源，`auto-os` 验桌面装配。按 V-02 关闭 AC-02；需要通用桥修复时交 `auto-ui` 的相应触面 owner。
- [x] **T-03（work，依赖 T-01，AutoEdit 正式复验依赖 1321→1322→1323 落主）** 由 AutoUI 源/生成器 owner 解决 013 的实际绑定差额，App owner 执行三阶段 AddTodo。由 AutoEdit owner 消费 1323 落地候选，按 V-03 验完整业务。验 AC-03。
- [x] **T-04（work，依赖 T-02/T-03）** 清洁构建和安装采用同一候选的 Windows 发布与应用包，从真实桌面或 CLI 入口逐格执行 V-01/V-04，登记失败归口并复验。验 AC-01/04。
- [x] **T-05（review，依赖 T-04）** 独立核应用分母、所有已知缺口的真实 dispatch、逐格业务 oracle 和安装后负控，绑定计划 revision 和实际候选。验 AC-04/05。
- [x] **T-06（merge，依赖 T-05）** 核落主身份和变化触面，交 Windows 收据、关闭相关债务、更新路线图并归档。联合签收按路线图汇合 Linux 和批量回归收据。验 AC-05。

AutoLang 使用 `C:/Users/zhaop/.codex/worktrees/lang-1324/auto-lang`，分支 `codex/plan-1324-dev`，触及外仓时使用同组兄弟工作树。计划材料统一登记在 `D:/autostack/plan-artifacts/plan-1324`。

## 9. 复审记录

**2026-12-12 · T-06 落主与归档**。stage: merge，outcome: pass，PLAN-1324 r2 已完成 6/6。28 仓分别验共同祖先、落地主线、205 个有效路径、实际树和未提交跟踪文件差量，24 次快进，Explorer、Musk、UI、Lang 保留分叉合并。交付清单 SHA-256 85fbeb02ec149b60cf1a6704c928099ebb14eceda0537be9591ef361c37dc468。Lang 70c2b6c0fc9a，全部落地身份见[交付报告](../../reports/plan-1324-delivery.md)。RC-UI-01、D-1015-UI-ADD、M2 AutoUI 和两处路线图已更新。按原件和增量分别交给 1336，Windows 结果不代替联合签收。以下原路径用于溯源，临时文件按仓规回收。

**2026-12-12 · T-05 最终复审**。stage: review，PLAN-1324 r2，review_scope: final，outcome: pass，next: merge。[复审报告](../../reviews/1324-m2-windows-app-acceptance-review.md) 037461c9f9。冻结 28 仓 205 个有效路径，Lang 5777161d19，UI d3a4d21d，Man 4cac66cc，Web ca1fd8a。复核 AC-01～04 及 AC-05 合入前部分，原 Windows v12、单项增量、历史负控和实际补测分别计数。两轮退回已解决，保留超时与条件排除记录。后续为逐日过程，旧进度以本次复审和最终交付为准。

2026-12-10 · `stage: new`，`PLAN-1324`，`plan_revision: 1`，`outcome: pass`。依据用户本轮路线图与逐 App 验收要求及本计划 §4 的冻结收据。`next: work`，按 §8 前置开始，当前无实现或运行收据。

2026-12-10 · `stage: work` · `PLAN-1324 r1` · 开工。用户授权按 1324 → 029 的顺序执行，由当前 Codex 会话持有 1324。专用工作树位于 `C:/Users/zhaop/.codex/worktrees/lang-1324/auto-lang`，分支 `codex/plan-1324-dev`，起始提交 `ac9cb2e0326dc0a33086d375ef73b8e1de7567df`。冻结业务矩阵、候选及公开入口后做 T-02 与 T-03。AutoOS PLAN-096 负责 os-config 源码和后端统一供料，1324 负责实际安装成果及 Windows 产品验收。T-01 的计划进度在完成核对后记录。

2026-12-10 · `stage: work` · `T-01`。按 §5 冻结首轮源码、发行入口与原有业务判据。逐项映射 29 个 active App，加入 A01 退役迁移和独立 AutoEdit，另登记 13 个 CLI、服务和桌面组合收据点。检查候选源码对象全部可读取，OS-095 28 项首帧同清单匹配；历史 6 项首帧和 22 项诊断均保留原基线和作用域。范围与身份脚本执行 5.980 秒，通过。此轮没有产品运行结果。T-02 由 096 的 os-config 源码和后端供料以及本计划安装后验收共同闭合。T-03 先构建正式候选并重放 AutoEdit，同时核对 013 的真实生成入口。

2026-12-10 · `stage: work` · T-02/T-03 进展。os-config 工作树 `C:/Users/zhaop/.codex/worktrees/lang-1324/auto-os-config`，分支 `codex/plan-1324-config-backend`。从发行 gitlink `2e1b8cda` 对账，合并后端 54 个具名 HTTP API；原生桥有 17 个字面量 host-call 注册；模块侧栏 11 个导入中，直接在该注册表出现的为 `fetchModulesRaw`。这些统计是静态来源证据，实际 API 派发仍需安装后验证。

以当前同源受检 AutoUI 工具进行隔离 AV merged 启动。基线在 34.479 秒后以 `source.syntax` 拒绝参数名 `spec`。工作提交 `8937b7b0cc1ed498ce56bac23a14f6ca19b9efa7` 在两个后端面各改 37 处局部绑定或引用，API 名称和返回协议保持原样。同入口重放 44.269 秒，越过语法错误后在 Bind 阶段明确拒绝旧类型 `any`。依现行受检值表示继续迁移，T-02 保持未完成。

013 Gallery 固定源 `4a6de667` 已接 `value: .store.input` → `oninput: .SetInput` → `store.SetInput(text)`，保留真实 Enter 提交和 `store.AddTodo()`。旧 A/B 的源码快照没有该显式转发，原发布恢复合同继续逐格核对。当前只完成身份与源码对账。已将首轮 AutoEdit 正式安装及真实界面业务脚本排入本轮执行队列，等待同机构建占用释放。

T-02 补测。隔离诊断副本用受检 `dynamic` 替换旧签名拼写，从相同 AV 入口复跑 104.870 秒，未出现未知类型诊断。随后记录 162 条旧 JSON 原语拒绝，分别为 `get` 84、`type_of` 28、`len` 27、`get_at` 16、`keys` 7，同时有未解析的 HTTP 和 Term 宿主。对生产合并源采用与该诊断副本字节一致的 15 项签名变更，提交 `aa266b726bd091125d2840f9ed05f2ace3f609d0`，外置契约的动态签名保持原先形式待单独核验。公共 JSON/HTTP 与在途 PLAN-1327 的修复重合。T-02 仍需同源受检派发、终端桥和实际装包。

T-03 补测。以 Git 导出 013 的旧 A、旧 B 和当前源码三份，每份 6 个业务源文件逐一验证 Git 字节。各自使用同版本主题，投影只改 pac 的 Vue 渲染声明为 Rust。通过归档前保留的 AutoMan 工具（AutoOS 095，SHA-256 `0aa2cfb5e02a700f497a46190772426fa47742c3cadd07361d5809a0443e2d1b`）和与当前语言代码、UI 字节对账的 1323 AutoUI 工具，对当前源码执行 `auto gen <project> -r rust --delivery-root <staging-bundle>`，109.453 秒生成 5,817 个文件，随包资源校验 1.010 秒通过。由生成的 `View::input` 和 `AppMsg::SetInput` 静态确认向 `TodoStoreMsg::SetInput` 转发。实际编译、输入、提交、勾选及回退仍待验证。

T-02/T-03 候选重放。使用 PLAN-1327 已打戳的临时构建（AutoLang `d1fa30c1f19b6dd5cf93c0ffca8f93a7c2228940`、AutoUI `33b8690090555b01ba9dc6b5fe436411fa68865f`），经官方 `man-install.py install --profile ace-candidate --candidate-dir ...` 安装至隔离根，`verify --profile ace-candidate` 校验 5,457 个文件。安装 manifest SHA-256 `2a5c020201c3cfd847dc47e06b3ec093df6ad4318f8b528241dd1d81a487843b`。该候选承载定向诊断，正式同源 Windows 产品验收仍待复验。

| 模块与实际范围 | 本轮实际结果 | 证据与耗时 |
|---|---|---|
| os-config · 受检 merged 源装载 | 1327 消除了多数文本 JSON 和基本 HTTP 的源准入问题。运行仍在 Bind 阶段退出，剩余包括 JSON 键枚举、JSON POST、主题数据目录和 7 项 Term 宿主。 | `os-config/plan1327-diagnostic` 12.080 秒。大写 `Http.post_json` 的绑定诊断消失，但 AV 后端私有 HTTP worker 仅接受合成宿主地址，尚无实际网络派发证据。 |
| os-config · DELETE 源签名 | 独立仓提交 `62fb25a`，按已支持的一参响应接口判状态。首轮的双参绑定错误消失，余下 44 条诊断。 | `os-config/delete-response-probe` 33.552 秒。脱离原装配的标准库导入试探均留作诊断，未纳入应用。 |
| AutoEdit · 官方安装内 ACE/AV merged | 原提交 `b46d850` 能实际打开两文件，替换中文文本后保存多余的 `efore`。原因是全文编辑端点接收 UTF-8 字节偏移，调用以 Unicode 字符数作结束偏移。独立分支提交 `588cd0d2946a570ebdb874e1fece491245faf001`，两处全文编辑改用 `len_bytes()`。 | `auto-edit/av-merged-save-staged-1327` 76.860 秒，原文件 26 字节，误写 31 字节，预期 25 字节；`auto-edit/av-merged-unicode-fix-1327` 46.209 秒，修后逐字节一致。 |
| AutoEdit · 同安装同修复源完整正控与部分负控 | 文件树打开 A/B、用原标签复用 A 的缓冲区、替换保存、关闭文档后从文件树重新打开并验证保存标记、非法 UTF-8 保存受控拒绝且原字节保留。应用正常退出。 | `auto-edit/av-merged-reopen-1327` 47.225 秒，各业务段 9.045 / 2.183 / 9.201 / 3.493 / 0.482 秒。冷启和应用关闭计入总时间。坏路径/缺能力、A2R 和所修 EOL 触面仍待确认。 |

首轮统一安装准备等待同机现有 Cargo/nextest 工作约 55 分钟，期间没有启动该构建；AutoEdit 修复换 pin 后撤销原排队命令。1327 隔离安装仍可供定向复验。独立 A2R 准备按当前修复源和工具身份执行，冷启停留/测试等待与同机构建占用分别记录。

AutoEdit 后续定向验收仍钉同一安装与 `588cd0d`。ACE/AV split 通过与 merged 相同的 5 项真实交互，运行 64.979 秒并正常退出，路由证据显示受检回环后端。另在 merged 通过中文文本 LF→CRLF 转换并逐字节保存（53.817 秒），打开不存在的文件走具名错误且两份对照文件不变（38.751 秒）。收据分别位于 `auto-edit/av-split-reopen-1327`、`auto-edit/av-merged-eol-1327` 和 `auto-edit/av-merged-bad-path-1327`。合约中的缺能力负控仍待验证。

真实安装的 AutoEdit A2R 公开入口复现以下差额。 `auto run -r iced` 的 merged/split 请求分别在 3.021 / 3.113 秒被 `ace.iced/multi-unit-unsupported` 拒绝。AutoEdit Design 005 的包模式入口 `auto run -r rs` 返回 `Unknown render target: 'rs'`（3.044 秒）。旧提示中的 `AUTO_UI_ENGINE=a2r auto run -r vm` 在 Windows 按退役规则返回 `ace.ui/vm-retired`（2.876 秒）。`-r av` 的请求守卫显式选 ACE/AV。包模式工具入口可做隔离诊断，正式公开入口仍需 AutoMan 与 AutoUI-tools 接线才能验收。

对账 PLAN-1327 首轮 28 个显式 A2R merged 应用诊断，28 个应用源 SHA 与 T-01 匹配，首帧 6 通过、22 条诊断（1092.203 秒）。`t04-diagnostic-a2r-crosswalk.json` 绑定原报告摘要、候选哈希与矩阵行，记录 A01 退役迁移、A29 native 和独立 AutoEdit 不在该批次。实际安装的业务格待按各应用原有入口和断言逐项核准。

013 正式安装入口另有可复现的供料断点。同一隔离安装以 `auto gen <013-project> -r rust --delivery-root <bundle>` 在 0.792 秒拒绝生产者 SDK。安装 manifest 的 profile 为 `ace-candidate`；`auto-generation-core/src/source_owner.rs` 交付的 UI 来源与语言 SDK 校验接受 `full`，入包检查还要求实际发行 SDK 已退役的 `crates/auto-lang`。正式产物需要可用的受检 Rust 生成与依赖闭包，需与 AutoMan/AutoLang/AutoUI 发布归口一并核定。保留已生成的隔离探针供实际 AddTodo 行为诊断，原 A→B→恢复 A 交付收据仍待补齐。见 `todo-delivery/installed-generation-1327/receipt.json`。

A2R 包模式隔离诊断使用同一安装的 `auto-ui-tool.exe --internal-vm-exec-ace <app.at>`，显式设 `AUTO_UI_ENGINE=a2r` 与 merged。确认进入包车道，已生成 69,817,747 字节 Rust，仍在 `rustc` 编译阶段时触及 480 秒首帧预算并回收，收据共 483.005 秒。该次没有窗口和业务证据；与公开 `-r rs` 的参数准入故障分别跟踪。Todo 基于源码生成的探针在资源释放后复验，资源校验通过；`cargo generate-lockfile --offline` 在 0.133 秒具名拒绝交付包缺失的 `crates/native/Cargo.toml`（`auto-ui-runtime` 所需 `ace-native`）。Rust 应用编译和 AddTodo 交互阶段均未执行。这一依赖闭包差额独立于正式安装的 profile 准入差额。基础验收进度保持 1/6。

2026-12-11 · 重开本计划原工作树组，续用 AutoEdit `588cd0d`、os-config 既有修复及同组发行依赖。T-03 按 AutoEdit Design 005 已定稿的运行入口补齐两个公开路由边：AutoMan `d297978`/ `0d689f5` 登记 `auto run -r rs` 及候选准入，AutoUI `e5f49fb5` 复用受检包窗口和 backend topology。前端工具进程接收 `AUTO_UI_ENGINE=a2r`，`--no-merge` 保留受检 split。当前正在编译；本条为实现记录，尚无新入口实机通过结论。

T-03 交付包。AutoLang `cbe9701b36` 校验并接收真实 `ace-candidate` SDK 的源码归属与哈希，AutoMan `5b84e13` 补齐 stdlib 与语法输入，AutoUI `baa43322` 按该 SDK 的可用包投影，剥除造成 Cargo 解析失败的仓内测试依赖。从已生成业务源的隔离副本验证新闭包方向，`cargo generate-lockfile --offline` 18.00 秒 exit 0，旧候选缺 `ace-native` 的解析故障消失。该副本尚无实际应用构建及 AddTodo 运行结论，后续从新安装重生成。

T-02 受检后端。os-config `d15e330` 把三处仅需判断存在性的键操作改为受检 `json.has_key`。用 1327 最后盖章工具 `308813b8288563d3b88b83b0d549bb5061a01136ade3c798f257579f802b6174` 实际重放 46.869 秒，已越过这些绑定。AutoUI `5fe0cf84` 补后端键枚举、JSON POST、用户数据目录和会话拥有的终端接线，os-config `4873ea5` 更新消费。后端真实派发、非法输入和关闭回收仍待新工具验证。1327 最后一个固定组正式交付仍在途，本计划待其共享 JSON/HTTP 修复入主后核同一发行身份。

T-04 对账 1327 最终审计 `audit-28-final/report.json`，28 个应用源 pin 与本计划 T-01 匹配，1077.309 秒，首帧 9 项通过、12 项 AV 后端诊断、3 项源码诊断、1 项会话诊断、3 项超时。对账见 `t04-final-1327-crosswalk.json`。该批次无安装后业务收据。

T-02 宿主定向验证。AutoUI `a2223ad4` 保留原系统信息提供者，`cfb7c45f` 增加受检 API 派发覆盖。以本计划 `host.rs` 和候选的实际编译依赖执行探针，有序且包含转义的键、非法对象文本、平台数据目录、未拥有的句柄和回环 JSON POST 的方法、请求头、请求体、响应均通过。显式加载本地 AutoTerm DLL 后，真实终端创建、调尺寸、命令回显、跨会话拒绝和会话析构清理在 0.477 秒通过。未安装 DLL 时报告缺失且启动返回 0。收据 `settings-host-probe/terminal-runtime-with-dll.json` 记录 DLL SHA-256。实际配置应用和正式包里的 DLL 装配仍待验收。

T-02 外置后端核账。`os-config/api-crosswalk.json` 按源码 SHA 对账 55 个前端导入，本地声明覆盖全部（54 个 `#[api]` 和 1 个类型），外置 `.at` 声明缺 7 个终端函数及 `SysDiskItem` 类型，外置库目前仍有 17 个原生注册。`resolve_back_api` 优先读取本地契约。`f4ff3bf` 把外置库的 ABI 及原有原子写入/锁操作迁到正式 `auto-host-runtime`，保留既有原生注册与配置数据格式。锁定的 Windows Cargo 依赖解析通过，无旧 `auto-lang` 包。外置库编译、注册调用和未覆盖 API 走受检后端的实测待完成。收据位于 `os-config/native-backend-metadata.json`。

T-03 入口和源码来源定向验证。`cargo build -p auto --features ace-candidate` 通过（离线单 job，dev 无调试符号，1461.776 秒）。以该 `auto.exe` 和 AutoMan `4b57691` 的后端样例重放 `-r " RS " --no-merge`，同时开启候选门、设置继承引擎 `ace` 并指定缺失工具。1.001 秒进入 `engine=a2r, topology=split` 后按工具发现错误退出。`sdk-source-owner-probe` 用变更后的源码校验器读已验证的 1327 安装 SDK，通过包哈希核对和 `auto-ui-runtime`、`auto-ui-tools`、`auto-web` 归属检查。收据见 `rs-cli-checked-split-negative.json` 与 `sdk-source-owner-probe/receipt.json`。正式 AutoUI 工具构建和配对安装进行中，实机业务验收待其完成。

T-03 AutoEdit 权限负控。复用已验证的 1327 隔离安装，在 ACE/AV merged 中文文档编辑后由 Windows 只读属性拒绝写入。`588cd0d` 虽保留原字节却显示 `saved`（49.290 秒）。受检 `File.write_text` 的契约为 `Unit`，首次尝试直接比较返回码在 Verify 具名拒绝；`16fed8d` 采用原契约的盘面读回，前端仅在成功时清除 dirty 并运行保存钩子。同一实机负控通过（44.180 秒），显示 `save failed`、原字节保留、恢复写权限后无需重复输入即可保存并逐字节比对，正常关闭。记录分别在 `auto-edit/av-merged-readonly-baseline-1324`、`auto-edit/av-merged-readonly-fix-1324` 和 `auto-edit/av-merged-readonly-readback-1324`。新源 pin 的常规编辑回归和同发行候选 A2R 仍待验证。

T-03 后续常规回归。`16fed8d` 在 1327 隔离安装通过 AV merged/split 的真实打开、切换、全文替换保存、关页重开和非法 UTF-8 拒写，分别 53.594 / 64.010 秒，均正常退出。收据 `auto-edit/av-{merged,split}-save-readback-confirmed-1324`。重放在盘面变化后还等待保存处理器确认，再检查标签关闭。T-02 同时把此前识别出的 `File.write_text` 无写结果语义用于 os-config 主题持久化（`5abc5f9`），拒写须核对读回，完整配置应用的验证仍待执行。候选编译依赖链接的 `checked_settings_keys_preserve_order_and_terminal_handles_are_scoped` 通过，实际派发用时 0.21 秒，见 `settings-av-api/run.log`。

T-03 候选实际安装。AutoUI `a2223ad4` 的 `auto-ui-tool` 构建通过，959.407 秒。`scripts/man-install.py install` 及 `verify --profile ace-candidate` 对与 AutoMan `4b57691` 配对的双工具包通过，校验 5,697 个文件，见 `rs-install-verify.log`。安装中 `auto run -r rs` 已由真实工具进入受检 A2R merged 包车道，编译及首帧仍在观察。该配对安装首轮 013 生成在 UI compiler 的开发依赖路径投影失败，另有合并后端的旧箭头注入导致端点编译拒绝。AutoUI `157365ba` 按候选 SDK 已规范化的路径验证投影，保留后端源签名语法。对真正安装 SDK 的 6 份清单重复投影验证幂等，并以所装候选实际编译依赖转译真 Todo `api.at` 的端点体，均通过（`todo-delivery/installed-projection-probe`）。配对工具重建、正式重生成和应用交互待验证。

T-03 AutoEdit A2R 首帧和业务分格。实装公开命令 `auto run -r rs` 以 `588cd0d` 启动 merged，548.829 秒显示首帧，实际打开 A 和 B。原生窗口截图见 `auto-edit/a2r-installed-merged-1324/auto-edit-a2r.png`。切回 A 时未变更活跃标签。复用同一 SHA 校验的模块和已确认文件 B 加载完成的重放复现。`auto-edit/a2r-merged-tab-ledger-1324/checked-window.json` 显示 `TabActivate` 到达 A2R guest 后以状态 -1 回滚，`stale_rejected=0`，AV 包侧 `WantSelect`/`TreeSelect` 均成功。包侧共有 4 个标签，guest 模块收据只导出 `st_tab`、`st_tab_count` 等标量，未导出 `st_tabs` 记录列表。此状态差额需在 1327 的最终候选上对账。普通数组索引点击小包对照能由 1 切换到 0（`a2r-indexed-event-probe-r2`）。A2R 的保存和重开尚无通过结论，split 仍在冷编译。

T-03 013 配对更新。装入 `157365ba` 重建工具配对后，清除本次进程的工具覆盖，`auto gen <013-project> -r rust --delivery-root <bundle>` 通过，生成 3,147 个文件。随包 `verify.py` 的资源与主题完整性检查通过，`cargo generate-lockfile --offline` 通过。生成源码含实际 CRUD 端点和 `TodoStoreMsg::SetInput` 转发。见 `todo-delivery/rs-route-installed-r2-1324/retry/progress.log`。应用构建、业务输入、勾选及 A/B/恢复 A 仍待验收。

T-03 A2R split 冷启复验。相同配对安装及应用 pin 以 `auto run -r rs --no-merge` 在 530.216 秒出首帧，工具日志确认回环地址和受检后端。文件树逐一打开两文档通过，但切回 A 再次超时，和 merged 定位相同。见 `auto-edit/a2r-installed-split-1324/receipt.json`。两种部署形式的首帧均有实机证据，标签切换与后续业务仍未验收。

T-02 原生装载复验。`auto-os-config-back` 在 `5abc5f9` 以 Windows `cargo build --locked --offline -p auto-os-config-back` 构建外置 DLL 和服务，279.988 秒通过。以正式 `auto-host-runtime` 装入真实 DLL（SHA-256 `d0226c5ab1cc8bd97fd7e7bb2bcd807452c954be0f3439d3f58b50ae2edb159c`），17 项既有注册到位。隔离注册表的模块和分组可读，配置写入有旧值备份，非法 JSON 拒绝且字节不变，卸载并重新装入 DLL 可读回新值。见 `os-config/native-abi-probe`。整套桌面安装、前端实际 `modulesCount` 以及 AV 主题读写真值仍待 1327 配对候选复验。

T-02 实装入口定位。使用第二版配对安装和实际外置 DLL，公开 `auto run -r av --no-merge` 正常识别 `pac.at` 外置目录、加载 DLL 并创建受检回环后端，15.683 秒在 `modulesCount` 收到原合同所述 404（`os-config/installed-r2-probe`）。`b28890d` 补前端模块侧栏的 10 项原生查询注册，真实注册函数测试覆盖顺序、分组成员、归一化 ID、独立项、越界和坏输入。以相同编译依赖构建此版 DLL 重放后越过 `modulesCount`，15.649 秒在下一项 `fetchDesktopCfgSafe` 收到具名 404（`os-config/installed-r2-native-projection-probe`）。`6c911fe` 补原生桌面配置投影和字段读取，接续复验。

T-03 013 实际 Windows 构建。第二版官方交付的 `cargo build --locked --offline -p todo` 到 `auto-stdlib-assembly` 拒绝缺少 `include_str!` 输入 `crates/auto-macros/src/lib.rs`，exit 101（`todo-delivery/rs-route-installed-r2-1324/retry/app-build.log`）。扫描该交付包 crate 的 `src` / `build.rs` 中字面量 `include_str!`、`include_bytes!` 与 `include!`，此为唯一未找到的包内路径。AutoMan `48c0008` 与 AutoUI `0a02f869` 把原文件作为发行和交付的编译期输入纳入校验，ACE 候选继续不把该宏 crate 装入 Cargo workspace。第三版工具、正式安装及实际构建正在重放。

T-02 外置后端实装业务通过。`6c911fe` 越过 `fetchDesktopCfgSafe` 后，下一处失败为 `loadAccent` 404。`797b757` 的外置 DLL 通过当前宿主 ABI 装载，补全四项主题偏好，使用原状态路径与锁内原子写。以第二版配对安装和该 DLL 从公开 ACE/AV split 入口重放，16.336 秒显示设置窗口，实际展开 `Acceptance` 组后出现隔离注册模块，受检回环 `modulesCount` 返回 10，和非空列表项数一致。主题从 light 写 dark，非法值保留原字节和其他字段，正常重开后从真实后端读回 dark。见 `os-config/installed-r2-settings-business-1324/{receipt,restart-receipt}.json`。AutoOS 注册桌面装配、全配置 API 与坏配置仍须按 AC-02 复验。

T-03 013 第三版。正式 SDK 校验 5,698 个文件，生成、资源检查、锁定均通过，原指纹源码缺失已越过。应用编译在生成的 `main.rs` 实际检出 10 条错误（`todo-delivery/rs-route-installed-r3-1324/app-build.log`），归为合并模块内属性位置、`TodoCompletion` 名义类型被生成为 JSON 别名以及对按值形参误加引用。`b6d43fe3` 把内部属性留在生成模块首部并把服务完成结构加入 013 后端声明，基于已安装生成器验证得到 `TodoCompletion { request, ok, status, rows: Vec<Todo> }`。`f7e0d3bb` 按生成目标函数签名匹配模块调用，用第三版实际失败 Rust 的 `update/delete/remove_completed/set_all_todos` 形态定向复验通过。第四版使用这些源重新配对构建和安装。应用业务及旧包恢复仍待完成。

T-02 同一隔离状态经 `auto run -r av` 的 merged 入口也显示界面并读回 `mode: "dark"`，工具记录进程内受检后端，正常退出，用时 5.122 秒。见 `os-config/installed-r2-settings-business-1324/merged-receipt.json`。

T-03 四、五版交付。第四版实际从安装 SDK 生成、校验、锁定，通过第三版的全部编译故障，剩两处消息派生所需的 `TodoCompletion: PartialEq` 缺失（`todo-delivery/rs-route-installed-r4-1324/app-build.log`）。`b7fcc7cd` 正式生成 API 值类型的相等比较，使嵌套的 `Todo` 与 `TodoCompletion` 可用于消息比较。第五版正在按同生成入口重放。第四版安装对旧 `-r vm`、`-r rs --server vm`、`-r rs --render-queue` 均具名拒绝，分别为 0.15 / 0.33 / 0.17 秒，收据 `installed-r4-route-negatives/receipt.json`。

T-03 第五版已通过实际安装、生成、锁定和 `cargo build --locked --offline -p todo`，从该包启动后渲染 4 条原始任务。待首帧稳定再通过输入框键入标记，提交时列表停在 4 条且进程无法按回收等待退出（`todo-delivery/rs-route-installed-r5-1324/business-confirmed`）。生成的真实 `db::create_todo` 在同一赋值内两次获取 `NEXTID` 的 Mutex，暂存的右值 guard 尚未释放即申请写锁。`9847f87d28` 修复整数全局量的字面量自增，正式发射一次持锁的 `+=`，并增加真实 emit 入口的反例保护。第六版已排定新发射器用例、两工具重建、受检安装、离线构建和输入/提交/勾选重放。原生桌面键复验窗口激活返回 `failed to activate captured window`，重新选择后仍返回同一错误，未计入业务证据。

T-03 单锁修复的直接验证。以 `9847f87d28` 的真实发射模块转译锁定的 013 `db.at`，确认只生成一次加锁的自增。用原样发射的 Rust 后端编译隔离调用程序，无超时，新增两条不同 ID 的任务、更新勾选和读取已勾选记录均通过。见 `todo-delivery/global-increment-emitter-probe`。这项覆盖生成后端行为，第六版真实界面仍待配对工具和构建窗口。

2026-12-11 · `stage: work` · 复审核对。当前为 `executing`、1/6。T-03 中 013 R6 新增/勾选与 AutoEdit 两拓扑标签切换已过。按同一新版安装补跑 AutoEdit 完整业务，split 的延长取证重放通过打开和切换，两个替换输入已在受检包提交，点击“全部替换”后 25.623 秒内未观察到替换结果，原文件字节保持。见 `auto-edit/a2r-full-business-split-r2-1324/receipt.json` 与事件记录。A2R 的保存/重开和权限验收仍未完成。

T-03 013 交付恢复的原合同要求旧 A、候选 B、还原 A 各通过新增和勾选。PLAN-1015 的正式记录已确认历史包的 AddTodo 缺口，保留历史身份与失败，不以 R6 代填。新版安装用早期冻结的 `4a6de667` 示例副本试编时，因缺少 `b6d43fe3` 提交的类型化端点而在生成应用里报 E0609。随后从 `434bbb54` 的 Git 原样源码投影 Rust 入口，用新版具体安装正式生成、核包和锁定离线构建。候选 B 实窗重放以独有标记新增，任务数 4→5，勾选后经 Completed 读回，历时 2.392 秒。B 的缺资源副本具名拒绝，上一版 R6 的清单和可执行文件身份保持。见 `todo-delivery/current-b-exact-source-1324/{business/receipt,missing-resource-negative}.json`。

T-02/T-04 仍缺 AutoOS 正式桌面装配与逐产品业务、安装、恢复及负控收据。AutoOS PLAN-096 仍为 `drafting`，负责产品源与组合 gitlink；PLAN-1327 仍为 `executing`，相关首帧审计不替代已安装业务。T-05 最终复审与 T-06 归档合并清理等 T-04 证据闭合。

2026-12-11 · `stage: work` · T-03 导入 Store 的写入、命令与读取统一由持有该 Store 生命周期的受检会话执行。`auto-ui@685a79af` 同时处理帧点击、根消息与桥状态读回，独立组件的 A2R 派发保留。定向受检 HTTP 三个用例全过，总测试时间 0.280 秒。以新工具、固定 AutoEdit `16fed8d` 和同源 guest 的两拓扑对照，真实替换保存、关闭重开、非法 UTF-8 拒写均过，88.434 / 79.948 秒，正常退出。新版安装校验 5,698 项，`store-owner-installed-*` 保存正式路径完整业务和分支负控。

T-02/T-04 准备。用新候选安装的 A11 固定 `68588862` 在公开 ACE/AV 独立入口实窗验证 `2+3*4=14`、除零、清零后 `8-3=5`，5.884 秒正常退出。该项独立入口可复验，不代实际桌面装配。取得 T-01 固定 AutoOS `1945bd6` 的 `ui-desktop.exe` 并完成盖章，收据保留 `t04-windows-settings-desktop`。先以 A11 与 A28 的注册条目开展真实装配验证；全量矩阵未核销。

T-03 AutoEdit 专项已按 `rs-route-store-owner-1324` 公开安装入口补齐。`verify-store-owner.progress` 的八项脚本均为退出码 0，覆盖 ACE/A2R merged 和 split 的完整编辑、拒写重试、缺路径，以及 ACE/AV merged 和 split 同源完整业务。A2R 实际窗在同一受检 Store 会话中编辑、逐字节保存、关页重开。拒写控制保留原字节及待保存编辑，移除拒写条件后成功写入。计划的 AutoEdit 验收项已有证据，T-03 的 013 历史恢复缺口继续单列。

013 已把 R6 与候选 B 做实际恢复演练，保留包内运行目录，分别用三个唯一标记新增并勾选，均由 4 增至 5。B 的缺资源副本拒绝后，R6 清单、程序和资源字节保持一致，恢复后的 R6 与初次启动身份相同。见 `todo-delivery/fixed-candidate-recovery-rehearsal-1324/rehearsal.json`。此演练先于 r2 授权，作为定向证据保留。

2026-12-11 · `stage: new` · `PLAN-1324 r2` · `outcome: pass` · `next: work`。用户明确选择“改用已验证的 R6 作为恢复基线 A”。按 §5 固定的 A/B 程序和清单 SHA 在新的隔离安装目录，由原业务入口执行 V-03。§5 的 SD-01 仅变更 013 的 M2 恢复基线，历史 A 故障结论保留。

2026-12-11 · `stage: work` · `PLAN-1324 r2` · T-03 的 V-03 通过。原包按 §5 SHA 固定后移至独立安装目录，实际独立窗执行 R6 A、损坏 B 拒绝后的 A、B、恢复的 R6 A。四次从 4 条增至 5 条并勾选，Completed 中读到各自唯一 marker，分别 1.935 / 1.441 / 1.872 / 1.577 秒。缺资源 B 的正式校验退出 1，启动指针继续指向 A，两个完整包各 3,150 个文件前后逐字节 SHA 对账一致。收据 `todo-delivery/formal-recovery-r2-verified/receipt.json`，SHA-256 `4c5e6a4a824081188be1eb1929eb9d2e73ad8132a5d72decfbcd8684b7af322f`。AutoEdit 还以更新后的正式 CLI/工具 `rs-route-desktop-external-backend-1324` 复跑两种 A2R 拓扑的完整编辑、拒写重试、缺路径，以及两种 AV 拓扑完整编辑，八格均返回 0。见 `verify-desktop-candidate-auto-edit-{merged,split}.progress`。独立复审及债务台账发布沿 T-05/T-06 办理。

T-02/T-04 真实桌面首轮。已安装、校验和盖章的 Windows `ui-desktop` 实际识别和拉起 A11 与 A28。A11 成功停靠，默认 ACE merged 的 A28 子进程因桌面入口未装载 `back.project` 声明的 DLL，转而编译本地 AV 后端并拒绝 JSON 原语等绑定。见 `t04-windows-settings-desktop/{desktop-evidence.json,entry-trace.jsonl}`。`auto-ui@eca6226a` 让桌面直启复用正式外置后端装载入口，在选择拓扑前装载 DLL，并持有其生命周期。单项解析测试通过（0.010 秒）。用 `auto-os@1945bd6`、`auto-calc@68588862`、`auto-os-config@19f5086` 盖章并安装后，A11 和 A28 在默认 ACE 实际进程和窗口隔离、停靠、激活、关闭回收及重开均通过。见 `t04-windows-settings-desktop-current/{source-receipt.json,progress.log,desktop-evidence.json,entry-trace.jsonl}`。此次桌面清单只包含 A11 与 A28。隔离副本缺少 DLL 时，实际子入口退出码为 1，报告 `backend_load_failed` 和搜索路径。

T-02 真实主题按钮最初在两拓扑触发外置后端 HTTP 404。`auto-os-config@8830410` 补 `editField`，保留一层和两层路径、标量类型及对象键序。第二轮写盘后触发 `ObjectMissing`，原因为成功回包缺少受检 `OpRes.error`。`19f5086` 补齐五项使用同一合同的原生变更回包，正式 DLL 构建通过，原生库测 42/42 通过。`os-config/installed-native-op-result-candidate-1324` 的 AV 原生分组、模块计数 10 与非法值保旧验证通过。merged 和 split 实窗分别在 17.493、16.642 秒完成深浅切换、Solarized 跟随系统、保留 dock 字段及正常退出，同一状态重开后均从新会话读回策略。`os-config/a2r-native-op-result-preflight-1324` 的 A2R split 也通过分组、模块计数 10、非法值保旧和有效主题回读，共 52.840 秒。正式全量产品供料和本地后端形态仍另记。

T-02 同一正式安装、源码和 DLL 的 ACE/A2R merged 与 split 也完成真实按钮驱动的深浅主题和 Solarized 跟随系统写入。两种拓扑重启后均从新会话读到 `cfg_theme_family: "Solarized"`、`cfg_theme_mode: "system"`，并正常退出。见 `os-config/a2r-native-op-result-preflight-1324/a2r-ui-theme-{merged,split}/{receipt,restart-receipt}.json`。

T-04 A12 钟表的原 `ace_acceptance.py` 中旧 VM 拒绝项仍通过。三个历史业务脚本依赖的组件 runner 状态在当前 package lane 为空。使用固定源 `bb8684d` 与 `rs-route-desktop-external-backend-1324` 的公开 ACE/AV 独立入口，实际按键验证一分钟预设、计时递减、暂停后保持 59750 毫秒、重启计时、取消归零及正常关闭，共 4.551 秒。分别保留 `t04-clock-standalone/acceptance.log` 和 `t04-clock-current-timer/receipt.json`。A12 桌面和其余适用收据继续单列。

T-02 本地受检后端复核。只在隔离副本撤去 `back.project` 以选择声明的本地源码形态。正式安装工具在 3.066 秒退出 1，首错为 `json.type_of`，共有 156 条旧 JSON 原语拒绝。相同源码用 PLAN-1327 `candidate-http-repair` 工具重放仍退出 1，首错移到 `json.keys`，另有 JSON 参数、类型及宿主绑定差额。证据分别为 `os-config/local-checked-source-current-1324` 和 `os-config/local-checked-source-1327-http-repair`。本地源码形态和正式产品组合供料仍需 AutoOS PLAN-096；PLAN-1327 共享候选仍有固定回归门。

T-04 产品预检。用正式安装的 Tool 与冻结源码原跑随仓套件，A07 扫雷 9/9、A09 系统日志 4/4、A22 相册 4/4。A07 的早期通用 MCP 按钮探针未派发，已用原 B-A07 确定性窗口套件证明揭开、标记、负控、胜负、重开及资源隔离。A06、A16、A27 在现候选有启动诊断，改用 PLAN-1327 修正候选后，A06 的首错变为字符串索引，A16 保持后端 `auto` 绑定缺失，A27 保持 `const` 不准入。A23 的 `fs.write` 在本计划安装工具拒绝，1327 修正候选上原套件 4/4 通过。A16 已从正式 A13 pin 补齐相对组件依赖后复跑。按归口与后续最终发布重新核对。见 `t04-preflight-current.json`、`t04-pinned-product-suites*` 与 §5 固定清单。

T-04 原套件串行对照保留 A21 音乐播放器 3 项红与 A24 系统监控 2 项红。A21 的 5 秒 WAV 读为 0 秒，后两项未见预期媒体实例。A24 两项均到窗口验收期限时仍不足 6 帧。各执行 23.978 / 52.429 秒，见 `t04-pinned-media-monitor-serial`。`t04-preflight-current.json` 固定 31 个产品和 13 个 CLI/消费者的逐格状态，AutoEdit 完成 V-03，有定向收据 13 行，30 行仍缺正式安装业务收据。T-04 最终执行需统一产品和共享运行时供料；该清单记录的定向证据按身份与断言核销。

2026-12-11 · 上游对账。本会话按授权接手 AutoOS PLAN-096。「排查 AutoOS Rust 适配问题」会话继续处理 PLAN-1327 r3 的 Windows 固定回归。096 的 `auto-os-config@1afc719` 消费此前 1324 的原生桥提交并补齐设置编辑路由，当前实窗 AV merged/split 两格完成选模块、添加块、保存和旧数据备份。Solitaire `a43a351`、Tetris `a06b6b6` 均有原套件 4/4 的冻结工具验证。源码、装配与正式发布产物的统一签收继续跟踪 [AutoOS PLAN-096](../../../../auto-os/docs/plans/archive/096-os-apps-source-cleanup-and-config-backend.md)。

上游 096 的 T-02 已完成工作验收。`auto-os-config@1afc719` 的 AV / A2R × merged / split 四格均通过选模块、编辑、确认保存和备份。与 AutoUI Compose `8bb68fab` 配对的本地 `.at` 和原生 DLL + 受检回退均实际启动，混合 split 在 UI 看到非空分组，API 准确计数 12 并通过 7 项会话终端端点。见 `D:/autostack/plan-artifacts/plan-096/settings-hybrid-checked-split/receipt.json`。1324 当前仍需 096 的产品源码与装包，及 1327 的正式固定回归候选，之后从同一安装入口进行 T-02/T-04 签收。

2026-12-11 · PLAN-1327 r3 的正式交付已从两仓默认分支和归档核验。AutoLang 实现 `8a567333ed`、归档 `c3fb6429f8`，AutoUI `c00f6a61`。固定范围复验与 28 个应用首帧审计遵照 1327 的签收范围，继续作为本计划逐格业务和装包复验的输入。AutoOS PLAN-096 已发布源码组合 `61f24aa3476745c502f498bfd8a43c9448aded0c`，28 个注册仓健康闸门和新 gitlink 上的 V-NEG/B-A01 5/5 已核验。Windows 安装入口揭出的受检 Rust 服务 SDK profile 与 Web 源发现缺口，以及桌面候选印章的随包收录，均在 096 的组合候选修复并复验。本计划仍沿用 T-01 的 31 产品、13 消费者分母，T-02/T-04 的盖章安装候选和业务收据由同一生产者组合统一签收。

T-03 013 Todo 第六版整包已通过。`rs-route-r6-1324` 安装收据核对 5,698 项 SDK 文件，以 `auto-lang@9847f87d28`、`auto-ui@b7fcc7cd` 和 `auto-man@48c0008` 重新生成、校验并离线构建。两次独立启动同一 `todo.exe`（SHA-256 `124f225e4f92647cfc83cd4b5e712885e11386300e2b59e891a809e611274a8b`），实窗键入并提交，任务数由 4 增至 5，勾选后在 Completed 筛选中读回标记。整段分别耗时 1.996 秒和 3.102 秒，见 `todo-delivery/rs-route-installed-r6-1324/{business,current-turn-business}`，含每步界面快照。A→B→恢复 A 验收继续独立记账。

T-03 AutoEdit 的标签事件已定位到受检包与 Rust guest 的状态边界。文件树和后续加载在受检会话中产生新标签，旧派发把帧中的 `TabActivate(i)` 送给仅导出标量和文本的独立 guest。生成的 Rust 对自身的 `st_tabs` 做索引，发生回滚。`auto-lang@83aa3e9c42` 给受检帧记录视图载荷来源并刷新包缓存版本，`auto-ui@434bbb54` 将此类事件交回生成该帧的会话，保留静态载荷及独立 HTTP 按钮的 guest 入口。此次修复不扩展 A2R 聚合状态 ABI。新版安装和两个拓扑的实际标签往返结果仍待回读。

T-03 标签回滚原样对照通过。已核验原 guest 的 DLL 收据后直接读回其启动标签数为 2，同一实窗回滚收据有 4 个标签。见 `tab-guest-startup-state.json`。固定原复现源码 `588cd0d` 和已有 guest DLL，仅切换到修复后的受检工具。merged（`a2r-tab-fix-known-repro-merged`）与 split（`a2r-tab-fix-known-repro-split-r2`）均通过实际文件树打开 A/B、由 B→A→B→A、标签号 3→2→3→2、各次复用原编辑缓冲区和正常退出。两种拓扑的 3 条 `TabActivate` 都在受检会话中成功，均有 1 次独立 Rust guest 派发，错误为空。首轮 split 在 20 秒读回期限后才完成该文件树选择，保留原收据，增至 60 秒后实窗重放通过。新版原生安装 `rs-route-tab-fix-1324` 已重建配对 CLI 与工具，`ace-candidate` 校验通过 5,698 项，当前 AutoEdit `16fed8d` 的公开安装命令重放仍在执行。

T-03 正式安装的当前 AutoEdit `16fed8d` 标签复验通过。`auto run -r rs`（merged，首帧 31.750 秒、切换段 9.964 秒、总计 74.847 秒）与 `auto run -r rs --no-merge`（split，首帧 26.104 秒、切换段 4.156 秒、总计 44.238 秒）使用 SHA-256 `01bede335e3c2cf91e68faeda4a8add45583472f25f51c319f9aa44a6064ffb6` 的候选安装和当前源码实际生成的同一 Rust guest。均从文件树打开两个文档，回读索引 2→3→2、真实文档标题和原缓冲区身份，三次 `TabActivate` 成功，无错误，应用正常退出。聚合核验见 `auto-edit/a2r-tab-fix-verified.json`。当前源码冷构建收据保留，首次读回因原 20 秒窗口到期，正式候选复验以已核验的同源模块重放。

同一提交组运行 `checked_http_root_action_keeps_captured_arguments_in_the_rendering_session` 单项回归，通过，测试体 0.420 秒。覆盖当前视图计算出的参数、常量参数、无参数 HTTP 动作及过期/未知目标。独立本机 HTTP 对照用新版实际工具收到 `/api/number` 的 200，并从 Rust 动作读回 `count=42`，随后由受检视图追加并切换到新行，`selected="added"`。早期自定义 `auto:back:` 端点探针的 `Fetch` 未通过，未计入该对照和产品验收。本轮未执行 013 A→B→恢复 A、AutoEdit A2R 的保存/重开与权限矩阵。

2026-12-11 · AutoOS PLAN-096 r1 交接组合 `61f24aa3476745c502f498bfd8a43c9448aded0c`、Windows 安装候选 `1327-f` 与双轨抽验。正式验收以清单身份和各格业务结果为准。见 096 Windows 候选交接（原路径 `D:/autostack/plan-artifacts/plan-096/096-windows-release-handoff.md`）。

2026-12-11 · **T-02 Windows 安装复验通过。** 候选 h 校验 5,728 个文件，安装清单 SHA-256 为 `738f52cc1707107a7b0346c25ef7f5acf27d97576aed5f2c9bdcee63cc3e7fa9`。固定组合在已归档的 096 和 1327 上补回正式 `-r rs` 入口及受检生产者 SDK。AutoLang `31eae8dd54`，AutoUI `3ea1dabaf9`，AutoMan `182883d0ad`，AutoWeb `9dee0d7c40`，AutoDown `e0be5c3e95`，AutoOS `f021cb1875`。设置源码 `1afc7198ae9d`。来源逐仓读回与安装清单一致。见 候选构建和安装（原路径 `D:/autostack/plan-artifacts/plan-1324/windows-candidate-1324-h`）。

候选 h 的设置 AV/A2R merged 和 split 共四格通过选模块、加项、保存及备份保旧字段，13.121–14.522 秒。主题和策略四格保存后重新启动，均读回 Solarized/system，写入 12.809–15.475 秒，重启读回 2.261–3.913 秒。AV 两个拓扑重开读回保存块。混合 split 两轨均从真窗口看到模块分组，读取 12 个正常模块与一个坏内容测试模块，实际 dispatch 为 13，坏配置报 `Failed to load config` 且原字节保留。七项 PTY 操作及失效句柄负控通过，13.106 / 13.178 秒。缺声明的原生 DLL 两轨均在装载处分别于 0.079、0.125 秒具名失败，原始配置无变化。旧非法主题负控仍由同原生实现证明保留原值。见 设置实窗写入与重开（原路径 `C:/Users/zhaop/.codex/worktrees/lang-1324/t02-settings-editor-h`）、AV 混合与坏数据（原路径 `C:/Users/zhaop/.codex/worktrees/lang-1324-runtime/windows-1324-install-h/settings-hybrid-negative-ace-split/receipt.json`）、A2R 混合与坏数据（原路径 `C:/Users/zhaop/.codex/worktrees/lang-1324-runtime/windows-1324-install-h/settings-hybrid-negative-a2r-split/receipt.json`）、缺后端（原路径 `C:/Users/zhaop/.codex/worktrees/lang-1324/t02-settings-native-missing-h-verified/receipt.json`）。

**T-04 首轮。** 096 的正式 f 桌面冷启、激活和关闭检查 28 格已执行，19 通过、9 项有具名诊断。h 恢复公开入口后，AutoEdit A2R merged 的冷启动 342.343 秒出实窗，380.018 秒完成文件树、切换两份文档、保存、重开和坏 UTF-8 拒绝。Jade Garden 的类型化栈遍历 `e0be5c3` 修复了绑定和首屏，原套件首次失败 3/4。AutoScape 的 ACE crate 迁移 `91ade26` 已可在固定源组锁定编译。启动证据和业务结果独立记账。

2026-12-11 · T-04 补验。AutoEdit 在 h 的 A2R split 冷构建首次超过 420 秒预算，保留原失败。merged 与 split 产出的 69,854,103 字节 Rust 源 SHA-256 均为 `807d95ba1cef291a30cfdb516d314d03ac653ac8160bb2caed86e0a3a7641f41`。以相同候选和该源码对应的 DLL，split 实窗经独立回环后端通过切换、编辑保存、重开、坏 UTF-8 拒绝，耗时 83.140 秒。不存在路径和拒绝写入后恢复分别通过，39.875 / 72.808 秒。merged 的对应负控通过，365.761 / 34.013 秒。见 各拓扑执行收据（原路径 `C:/Users/zhaop/.codex/worktrees/lang-1324/t04-auto-edit-h`）。

013 的恢复合同按用户已批准的 R6 基线 A 执行。A→B→恢复 A 各阶段均从真实窗口新增并勾选，破损 B 保留 A。另以候选 i 的正式 `auto gen -r rust --delivery-root` 新生成 3,171 项文件，装包校验与锁定离线构建通过。新生成的 `todo.exe` 实窗新增、勾选及 Completed 读回通过。见 R6 恢复合同（原路径 `D:/autostack/plan-artifacts/plan-1324/todo-delivery/formal-recovery-r2-verified/receipt.json`） 和 新生成包业务（原路径 `C:/Users/zhaop/.codex/worktrees/lang-1324/t04-cli-man-generation-i/business/receipt.json`）。

Jade Garden 在正式 h 加载受检 split，`auto-down@ac14b2e` 为写入设置 JSON Content-Type 并按 daemon 实际响应解码。原业务套件通过 4/4，含保存路径、精确文件内容和断线，49.962 秒。AutoScape 锁定原生编译后，使用 `auto-ui@34a28ab0` 的源码摘要核对通过原 Gallery 套件 4/4，6.950 秒。RQ 和下载交接仍需完整复验。CLI-GEN 的 `auto-gen@fe25272` 迁移后锁定离线库套件通过 22/22，包含真实样本 CDD 和模板渲染，发布 CLI 入口仍需验证。见 Jade Garden（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-jade-garden-acceptance-verified/receipt.json`）、AutoScape Gallery（原路径 `C:/Users/zhaop/.codex/worktrees/lang-1324/t04-autoscape-build/gallery-pins-verified.json`） 和 AutoGen 库套件（原路径 `C:/Users/zhaop/.codex/worktrees/lang-1324/t04-cli-gen/test.log`）。

候选 j 用 AutoUI `8f269099` 更新受检目录创建能力，安装校验 5,728 项，安装清单 SHA-256 `6f4f430f2dc6132baa3444bfab58f4ed5b116322f544fa35ebcce0212eac7cbd1`。Weather `3551d2a` 从同一工具正常打开，常规套件串行通过 4/4，23.555 秒。并发构建期间一轮保存后仍读到旧 `wind_unit`，保留原收据。在线 `Refresh` 触及受检 JSON 调用墙钟预算，实时搜索、失败重试和迟到响应仍需验证。096 正式 f 包的独立 A2R 首帧复跑通过 15/28，其余 13 项包含超时以及编译、后端和会话诊断。见 候选 j 装包取证（原路径 `D:/autostack/plan-artifacts/plan-1324/windows-candidate-1324-j`）、Weather 业务与在线诊断（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-weather-checked-j-weather-fallback`） 和 096 后 A2R 首帧复跑（原路径 `D:/autostack/plan-artifacts/plan-096/audit-28-after-delivery/delivered/report.json`）。

CLI-WEB 的独立安装校验 3,978 项，manifest SHA-256 `1fb321bf1277a0ff403e883e31736ea2d1c01964edc35ba265907c55322d9ef8`。`auto service --server rust` 用此 SDK 对六个真实 HTTP 端点读回预期类型和值，144.687 秒。首次冷构建超过 420 秒，复用同一源与同一 target 续编并完成回读。既有 AV 独立服务的 `/value` 返回 200 / 42，旧 `auto-web run` 具名拒绝。CLI-GEN 已运行 `autodbc` 和 `autodcm` 的 parse 和 gen 子命令，使用仓内 DBC/CDD 样本及模板各产两份 C/H 文件，均为 `engine=av legacy_dispatches=0`。坏模板退出 1，原文件 SHA 保持。Windows 调试工具随当前编译配置使用 nightly 标准库 DLL。见 CLI-WEB Rust（原路径 `C:/Users/zhaop/.codex/worktrees/lang-1324/t04-cli-web/business-rust-run5-receipt.json`）、CLI-WEB AV（原路径 `C:/Users/zhaop/.codex/worktrees/lang-1324/t04-cli-web/preexisting-direct-contract/receipt.json`） 和 CLI-GEN（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-gen-business-r2/receipt.json`）。

候选 j 的 RealWorld `08217e2` 和 Database `45e33c0` 修复原先的生成 Rust 编译失败。RealWorld 的源保留 UTF-8 字节长度编码与内容签名，匿名初始化传空元数据，三个实际 GET 均返回 200。原 3 项通过，88.195 秒。Database 在索引后克隆字段，原 4 项通过，158.336 秒，覆盖 SQLite 打开、模式读取、只读查询、拒写、错误路径和多会话。为各跑次单独设置 ui980 生成目录，保留原次共享 DLL 链接 1104 报错。RealWorld 的编辑稿持久化条目仍需另外核对。见 RealWorld 核验（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-auto-blog-checked-j/stock-isolated/receipt.json`） 和 Database 核验（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-auto-database-checked-j/stock-isolated/receipt.json`）。

AutoScape Gallery 4/4 之后，下载交接用原始 `ec841ef` 构建的 AutoGet daemon，SHA-256 `8196a5b818a57f7790da9c0159db7b321de547e94be1150b8756fbe08ddeab02`，在独立 Windows 用户目录使用 AutoOS 的正式 policy 配置。原 8 项全通过，36.290 秒，含可用性、源站文件、暂停恢复和桌面 `activate`。保留缺二进制、缺策略及下载路径不在授权目录的原次诊断。原生多窗口 RQ 主套件仍须迁移已退役的测试宿主。AutoGet 原 daemon 的 27 项真实服务套件通过；新受检后端的双消费者及重启回读、拒绝凭据和旧引擎拒绝通过，旧 VM proxy 和发布件验证须按当前正式入口补齐。AutoMusk 的冻结源码重新生成依赖锁后完成构建，四项原套件只有旧引擎拒绝通过，记录数为 0、保存报告 `no active record`。见 AutoScape 下载验证（原路径 `C:/Users/zhaop/.codex/worktrees/lang-1324/t04-autoscape-build/downloads-scoped.log`）、AutoGet 服务（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-autoget-build/service-suite-receipt.json`）、下载中心复验（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-auto-get-checked-j/reveal-typed/suite.log`） 和 AutoMusk 运行（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-auto-musk-frozen/suite-receipt.json`）。

Windows 28 格首轮分母与 31 个产品、13 个消费者的正式业务分母保持原样。当前 T-04 仍在执行，全部适用红项解决并复验后进入独立复审、合并、归档和清理。

候选 k 安装清单 SHA-256 `d31ecc8f0bfa5a231546add89cef5c5fbe63a2f57301ee8fb2af27fb6a1fcf08`，AutoUI `512fe797` 为受检后端补齐带 JSON Content-Type 的 PUT。AutoMusk `fc43295` 使用 daemon 的 JSON 写入协议，计划正文改用一次 JSON 解码。原失败对照确认打开实存计划触及 1,000,000 条指令上限，改后打开计划、创建、保存、重启读回、断线恢复、多实例与旧引擎拒绝 4/4，64.449 秒。daemon 在冻结源码组生成新依赖锁后锁定构建，其 SHA-256 已登记。AutoScape 的八项下载交接运行器在退出后还保留了测试托管服务，已核对路径并回收该进程，运行器返回 0。见 候选 k（原路径 `D:/autostack/plan-artifacts/plan-1324/windows-candidate-1324-k`）、AutoMusk 修复后收据（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-auto-musk-frozen/checked-k/receipt-json-decode.json`） 和 AutoScape 下载收据（原路径 `C:/Users/zhaop/.codex/worktrees/lang-1324/t04-autoscape-build/downloads-scoped-receipt.json`）。

2026-12-12 · T-04 补记。候选 m 安装 5,728 项，安装清单 SHA-256 `0949bd55004034eaea34cbf89ec333a7b54cb1d4c62f4180c9e69dc0aaf4bec4`，参与源及锁构建前后身份核对通过。l 安装验签通过后，来源复核发现工作树正在编辑，保留诊断并以 m 重建取证。AutoLang `300b95355a` 含受检服务的 JSON POST 转发和 Windows 本地时钟，AutoUI `512fe797`。见 候选 m（原路径 `D:/autostack/plan-artifacts/plan-1324/windows-candidate-1324-m`）。

- AutoGet `8dffaac` 的独立 Rust proxy 从正式 m 安装启动，原三项 C-02 通过，505.402 秒，涵盖真实任务文件字节、下载中心和服务一致、错地址、错接口与无凭据。旧式 Vue 发布件的 C-04 合同仍需对照当前包。Calendar 从正式 m 实窗读回 Windows 时钟 `2026-12-12`，历史数据迁移和负控通过。首轮未完成损坏存储复验及闰日编辑回写。见 AutoGet C-02（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-autoget-checked-m/receipt.json`） 和 Calendar 时钟（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-calendar-checked-m/native-host-clock.json`）。
- Chat 与 Reader 在正式 k 的独立首轮分别触及 90 秒与 120 秒上限，按原源码与同一候选完成冷编译后实际出窗，随后各通过原套件 2/2。冷启动超时保留，Reader 的 EPUB 与 PDF 承诺仍按各产品交付范围核验。Sys Monitor 在正式 m 实窗读回 Windows、20 个逻辑核和实际 CPU 型号。首轮旧式代理日志断言失败，改以页面从实际快照写入的主机字段校验，原 4 项业务通过。见 Chat/Reader（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-chat-reader-checked-k-r2`）、Sys Monitor（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-media-monitor-checked-m/A24/snapshot-suite-receipt.json`）。
- AutoShell 的 `ash` CLI 与 REPL 实测 34/34，独立 `ash-server` 构建后 worker 和 HTTP 的引擎合同 7/7。AutoAI `f1cac46` 使用同一 `ash.exe` 实际启动子进程，原 11 项通过。失败夹具要求当前 `source.undefined`、符号和退出 1，早先只匹配旧诊断词的断言保留原日志。AutoShell 图形宿主业务另有待验项。见 Shell 输出（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-shell-frozen/ash-verified-receipt.json`）、独立 worker（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-shell-frozen/server-tests.log`） 和 AutoAI（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-shell-frozen/auto-ai-live-current-oracle-receipt.json`）。
- Auto Code Rust 在正式 m 的 `auto rust main.at` 生成 17 模块，`rustc` 冷编译通过。实际 REPL 命令与隔离首启通过，Anthropic 与 OpenAI 两个回环夹具各收到两次请求并在第二次收到实际 `Read` 结果。首轮 Anthropic 测试桩缺 SSE `event:` 字段，按该协议补齐后通过。原 1188 T-07 其余腿单列。见 生成收据（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-code-rs/generate-receipt.json`）、冷编译（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-code-rs/native-receipt.json`） 和 双协议调用（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-code-rs/provider-business-r2-receipt.json`）。

2026-12-12 · 候选 n 用 D 盘新构建目录完成工具、CLI、桌面、负控、安装和来源校验。安装清单 SHA-256 为 `9e20d0450d5de0c77d2751066b27ea59c182981b546bae389c2e782b82814cd7`，验证 5,728 项。AutoUI `4210ffc60b` 把当前进程的媒体代理地址计入预处理缓存。A20 原套件首次播放仍超过 30 秒窗口，其余 8 项通过，连续重开、切片、真实媒体代理隔离、libmpv 回收和旧引擎负控均有实际收据。见 候选 n（原路径 `D:/autostack/plan-artifacts/plan-1324/windows-candidate-1324-n`） 和 A20 复验（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-video-proxy-cache-installed-n/receipt.json`）。

- Calendar `ed594209` 在正式 m 的同源同目标续编后通过原套件 4/4，含闰日编辑回写、跨月、旧库迁移和无效恢复。初次冷跑超时保留。照片库 A22 原套件 4/4，包含真实目录、损坏 PNG 回退、收藏、换肤和双实例。见 Calendar（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-calendar-checked-m/warm/receipt.json`） 和 A22（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-media-monitor-checked-m/A22/receipt.json`）。
- CLI-BOOK `54ee1fd8` 迁移到当前 `auto-host-runtime`，保留书稿、旧金样和全部 1,028 个既有校验对。明确把正文声明无法编译的递归枚举按受检 A2R 负控验证。锁定离线 78/78 个活动示例和 6/6 个验收测试通过，沿用原 950 个非活动格。见 书稿结果（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-book/negative-example-stock.log`）。
- CLI-VSCODE `81040d57` 从当前 AutoUI 生产工作区正式构建并安装 Windows VSIX `auto-stack.auto-lang@0.3.0`。实际包内 LSP 与构建二进制 SHA-256 相同，stdio 初始化、坏文档诊断 1 条、修正后清空、未知方法拒绝和退出 0 通过。见 VSIX 安装（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-vscode/isolated-install.log`） 和 LSP 协议（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-vscode/lsp-wire/receipt.json`）。CLI-CODE-RS 的参考 Rust 实现在隔离区更新依赖锁后实际通过 155/155，旧锁变化保留。见 参考 Rust 套件（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-code-rs/reference-r3-receipt.json`）。


2026-12-12 · T-04 新候选均校验 5,728 个安装文件。o 增补受检文件系统与 JSON 应答，p 补路径辅助函数，q 增补递归枚举拒绝诊断。清单 SHA-256 依次为 `726b10067489403993a637e02b224c3d699e1e7a3d87d014e691a62e40cb935f`、`1d8afa6e0248e029e0b505c7de992c652458a7d37afe97738ca1b0b5e4c905`、`2b23178bb55b8a809f356fe605c8de81d85a36711bc2f268cc4a845a3546c71d`。q 对应 AutoLang `4de1d8468e`、AutoUI `74b575fb17` 和 AutoOS `2eeded8a7d`，含 9 个更新的应用源码引用。文件管理器后续的源码提交待纳入新版装包。见 候选 q（原路径 `D:/autostack/plan-artifacts/plan-1324/windows-candidate-1324-q`）。

- Music `34a1666c` 将桌面后端配置为 AV。实际 n 套件 4/4，含播放和跳转、切换曲目、损坏输入、双实例和 libmpv 回收。Charts `008d8d5f` 在 o 通过 4/4，实际导入 CSV、保存项目、导出 SVG，删除源 CSV 后重新打开已保存项目通过。文件管理器 `47d26b49` 在 p 通过 4/4，含逐层导航、复制、移动、改名、冲突和权限拒绝后保留源文件。见 Music（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-music-stock-n-av/receipt.json`）、Charts（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-charts-checked-m/console-stock-o-r3.log`） 和 文件管理器（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-explorer-p-stock-r2/console.log`）。
- CLI-MAN 的 Core 与 Full 正式安装校验分别通过 2,614 和 5,652 项。两套安装的 `auto.exe` 各自生成并读回真实项目模板。两份清单 SHA-256 为 `5f7137f24af9839d20dc1ad4e6bf0f168404d22915cc42555c5681c69a032c4f` 和 `40a016c94d2d9c5086f810632d97e908cf96c471ac2820b6de31f7b27e173e75`。CLI-CODE-RS 注入坏源后正式生成退出 1，三份旧生成文件保持原字节，复原输入后再次生成通过。见 Core（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-man-feature-builds/core-verify.log`）、Full（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-man-feature-builds/full-verify.log`） 和 生成负控（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-code-rs/negative-generation-receipt.json`）。

T-04 按用户裁定，CLI-AGE 改用已签收的 `age-m2-20261206-post1249` 候选来源重建并实测。首轮冻结的 Windows runner SHA-256 `498ce81437d35526f964f264c466ed767dfe3ebfa4c33275e4e39ff1f0338181` 在现有产物中缺件，保留为原次阻断。复跑固定 AutoUI `deb0d921`、AutoLang `b12cf3770e`、AGE 源 `93b9f90e`，校验冻结 SDK 675 个基底、1,934 个 overlay 文件，并通过 Gallery 12/22/6 结构校验。原 AV/AC/A2R 业务和负控 8/8，单项最长 1.734 秒。AC、A2R 新建 Windows 冷包从中文空格路径执行各通过，2.873 / 3.126 秒。新建 ZIP 的字节身份按本轮清单记录。见 原签收（原路径 `D:/autostack/age-examples/docs/specs/auto-graphics/age-m2-acceptance.md`） 、实际三轨（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-age-m2/replay/showcase-m2-report.json`） 和 新建冷包（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-age-m2/pack/showcase-m2-package.json`）。

- Weather `44d3f73` 在正式 q 实窗从 Open-Meteo 获取实时天气，显示东京搜索结果，添加东京后实际写入城市文件，重开可见，文件字节保持。AutoScape `1699009` 对齐 Windows 主线程栈并通过原 `p001_v06_auto_os_desktop_protocol_launch`，RQ 实际 adopt、DisplayList v2 首帧和 Close 后回收通过，5.603 秒。改动前主线程栈溢出保留日志。见 Weather（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-weather-online-checked-q-add/restart-r2/receipt.json`） 和 AutoScape RQ（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-autoscape-current-rq/test-stack.log`）。
- AutoGet 从正式 q 使用 `auto gen -r vue` 输出实际 API client，原 C-04 发布清单、健康协议、重验和损坏拒绝通过，7.907 秒。见 生成（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-autoget-checked-m/release-vue-q/generate.log`） 和 发布验收（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-autoget-checked-m/release-vue-q/c04-only.log`）。
- 候选 r 校验 5,728 个安装文件，清单 SHA-256 `1b79dd44f1c8bf46f37332c57bcaf84f8b44236fd96c9107dbcaae60bb6100e7`。安装组固定 AutoLang `974a7f373a`、AutoUI `06b1ea7c` 和 AutoOS `1c9e6c9`。包内工具新增受检文件签名及本地时间供 Jade Edit 复验，装配纳入文件管理器、Weather 和 AutoScape 的更新引用。见 候选 r（原路径 `D:/autostack/plan-artifacts/plan-1324/windows-candidate-1324-r`）。

T-04 候选 s 安装校验 5,728 个文件，安装清单 SHA-256 `f3fdab48bdbf3d917bf72bcec8f3171a26850bdf0f51e7399d73b65cff4e27d7`，更新 Jade Edit `ec88a9b`。Jade Edit 在同引擎候选 r 实跑原 4 项业务，通过前置信息保留、重新打开、中文草稿的字符数/字节数/SHA-256、恢复副本、拒绝覆盖及多标签隔离。原测试绑定旧 REQ 日志的两项失败保留。见 候选 s（原路径 `D:/autostack/plan-artifacts/plan-1324/windows-candidate-1324-s`） 和 Jade Edit 实窗验收（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-jade-edit-record-j/r-checked-oracle/suite.log`）。

- CLI-CODER `0c7f622` 用直接子节点列表通过递归类型受检生成，并在 Windows 构建给生成后的服务设置 64 MiB 主线程栈。正式 r 的 `auto build` 实际成功，真实进程通过本地 Anthropic SSE、OPTIONS 204、项目状态回读和创建会话。会话列表请求返回合法空列表，尚无跨请求会话持久化证据。独立源损坏拒绝后保留旧的三份生成文件，恢复后逐字节一致。见 业务回读（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-coder/t06-win-r-official/receipt.json`） 和 生成负控（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-coder/negative-generation-receipt.json`）。
- 注册入口早期跑次使用默认桌面状态文件，并已发生写入。已停止该批次，新的注册运行器显式提供隔离用户目录和 `AUTO_VM_STORAGE_FILE`。保留当前默认状态。原安装 q 已记录注册入口的第一批成功项和早期生成根缺失项。s 重放确认同一注册启动中的两子进程争用冷 provider 输出，复现 MSVC LNK1104；AutoUI `c2ba9a18` 串行化同一根的 provider 构建，候选 t 重装复验中。另以 Windows 非侵入式栈抓取确认视频首例及部分桌面首窗长时间停在 NVIDIA/D3D12 初始化，保留默认、Vulkan 和软件渲染对照。见 注册入口失败（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-registered-desktop-s-pinned-scratch/auto-term/entry.jsonl`） 和 视频主线程（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-video-cold-debug-r/main-stack.txt`）。

### T-04 · 候选 t 和 u

- t 校验 5,728 个安装文件，清单 SHA-256 `9d83f6f807fbfcd1a9e1ecdf2e852dd9584b12affd660f72ca82c8205fa0bfad`。实际从已装配桌面启动 29 个注册项，分两组受检 App 14/14、14/14 和原生 AutoScape 1/1。每格核对接管的窗位和进程、激活、关闭及回收，使用 Windows 已支持的 Tiny-Skia 渲染设置。见 注册组 A（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-registered-desktop-t-group-a/summary.json`）、注册组 B（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-registered-desktop-t-group-b/summary.json`） 和 原生注册（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-registered-desktop-t-native/summary.json`）。
- A20 在同一 t 安装和产品原套件用 OpenGL 完成 9/9，共 51.191 秒。包括真实 libmpv 首帧、播放、跳转、暂停、关闭、恢复和多实例。保留默认 D3D12 在首播超时的原记录。AutoEdit `16fed8d` 在 t 的 ACE/AV merged、split 和 ACE/A2R merged、split 各通过 5/5。A2R 用同源码生成的已核验 guest，由正式公开入口真实切标签、保存和重开，路径缺失及拒绝写入后的重新保存也在两拓扑通过。保留前次空产物冷启动的时间结果。见 A20 原套件（原路径 `C:/Users/zhaop/.codex/worktrees/lang-1324-runtime/targets/t04-video-stock-t-gl-all/receipt.json`） 和 AutoEdit（原路径 `C:/Users/zhaop/.codex/worktrees/lang-1324/t04-auto-edit-h/`）。
- u 校验 5,728 个安装文件和 VNEG 5/5，清单 SHA-256 `3e49472b66b240279ea99cf69e039a573ccc1517ec86a407385cdc783fbab417`，与 t 使用相同 App 源组合。AutoUI `f2102b2c` 纳入外置 Cargo 清单的 UTF-8 安全扫描和受检无返回值 POST。两处定向测试各 1/1。测试夹具修订 `b8888373` 后，媒体缓存测试 1/1，PLAN-115 相关现有用例 14/14。见 候选 u（原路径 `D:/autostack/plan-artifacts/plan-1324/windows-candidate-1324-u`） 和 POST 测试（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-shell-checked-post-r2.log`）。
- A19 从 t 真实生成并启动原生 Rust 后端，在隔离数据目录完成创建与文件写入。使用产品的 Bearer 认证合同，验证匿名写入拒绝、认证会话、文章创建/读取/修改、评论和中文引号换行往返。原 13 项草稿测试有 5 项红，涉及中文草稿读回、条件保存、冲突及重启。生成 Rust 的 find 与 len 返回 UTF-8 字节偏移，旧 .slice 按字符走到错误位置。AutoBlog `de36271` 保留同一字节偏移，AutoOS `43bf90a` 纳入源 pin。原窗口路由中，作者页动作未到达草稿编辑器，该窗口跑次不计为写入成功。见 文章及评论（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-realworld-service-s/native-t-business-bearer-r2/receipt.json`）、草稿原失败（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-realworld-service-s/native-t-business-r1/receipt.json`） 和 窗口对照（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-realworld-draft-t-route`）。
- A05 Klondike 与 A08 Launcher 在正式 t 各通过原套件 4/4，分别覆盖发牌、撤销、实例隔离，以及搜索、筛选、错误来源拒绝和恢复。A06 Tetris 在原套件通过记录读取、多实例和旧引擎拒绝，冷启动棋局项超出 120 秒，以同候选续编重跑后 62.410 秒通过。见 Klondike（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-game-launcher-business-t/auto-solitaire/suite.log`）、Launcher（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-game-launcher-business-t/auto-launcher/suite.log`） 和 Tetris（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-game-launcher-business-t/auto-tetris/cold-continuation.log`）。
- AutoShell CLI、库、脚本 worker 及独立 HTTP 的通过证据有效。与 t 同源重建的 `ash-server.dll` 被正式 u 的 ACE/AV merged 入口实际装载，进入受检前端准备。图形端仍依赖旧隐式 SSE 字段注入和旧视图语法，真实命令输出与退出回收待证。候选 u 及其诊断供 [PLAN-1336 T-02](../1336-m2-retirement-tail-and-joint-acceptance.md#t-02-autoshell-gui) 的 GUI 修复重放。见 Windows 交接（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-shell-gui-handoff.md`）、真实 DLL 加载（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-shell-gui-exact-u/console.log`） 和 受检视图诊断（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-cli-shell-output-loop-u/console.log`）。

### T-04 · RealWorld 修复回归

- 正式 u 的 `auto service --server rust` 从已提交 AutoBlog `de362710e5121d2f7a189f71c9d3a702fea19799` 生成并实际运行同一 Rust 后端。原草稿套件 13/13 及文章、评论、认证组合用例 1/1。条件保存推进到第 2 版，陈旧版本写入返回冲突，第 2 版重启后读回。总计 386.50 秒，前两轮冷构建超时证据保留。见 正式业务收据（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-realworld-service-s/u-articles-with-drafts/receipt.json`） 和 运行日志（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-realworld-service-s/u-articles-with-drafts.log`）。
- v2 纳入修复 pin，安装校验 5,728 文件与 VNEG 5/5，清单 SHA-256 `a8859371040e1b0ce4bb1d9accd3dd8f9ec53db5f78fc0d50c0f8143d85db7ca`。从 t 到 v2 的发行目录和其余 App 源 pin 相同。正式 v2 用 Tiny-Skia 真实注册 023 RealWorld，109.670 秒通过出窗、停靠、激活、关闭回收和对照应用的进程/窗位隔离。见 v2 安装（原路径 `D:/autostack/plan-artifacts/plan-1324/windows-candidate-1324-v2`） 和 023 实际桌面（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-registered-desktop-v2-realworld-pin-tiny-skia/summary.json`）。
- v2 的公开 `auto run -r av` 在两个独立原生窗会话复验 RealWorld 作者页。首次实际点击新建，以输入控件写入中文引号标题与正文，保存后磁盘 rev 2 内容逐字核对，47.499 秒正常关闭。重开同一草稿，在产品支持的文本编辑器模式读回原文及同一个 ID/rev 2，46.240 秒正常关闭。早期脚本误向根壳投递页面动作，以及带自动取证退出的窗口测试对照均保留。见 实窗保存（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-realworld-v2-merged-gui-persist/receipt.json`） 和 实窗重开（原路径 `D:/autostack/plan-artifacts/plan-1324/t04-realworld-v2-merged-gui-reopen-plain/receipt.json`）。

<a id="windows-shell-v7"></a>

### T-04 · 2026-12-12 AutoShell Windows v7

接收 [1336 T-02](../1336-m2-retirement-tail-and-joint-acceptance.md#m2-autoshell-gui) 的 AutoShell c7f164a、真实 ash-server 及独立窗口收据。Windows 候选 v7 用 build-windows-1324-on-d.ps1 -Attempt v7 和 v2 的 AppSourcesControl，lang-1324-runtime 中 AutoLang 974a7f373a、AutoMan 182883d、AutoDown 1ba5f5d、AutoWeb 9dee0d7、AutoOS 43bf90a、AutoUI **7b5375fb613d77fa230a1223a5cd6c0e5f3b001d**。工具/CLI/桌面构建 14.936/1.149/15.177s，stamp 5.769s，VNEG 5/5 5.266s，安装 15.699s，verify 5,728 项 3.075s。复核源码与锁通过。安装清单 SHA256 9ba08fa50d7e52b83ff30c9bcdb5509b8aa3e347c6522a370308a735d893a59d，auto.exe fed89fc27885372068919fd0f9c811e092efe818780ad07e4e0e147fc22fc79a，auto-ui-tool.exe 23244d47d1c652499e0328c997366f0eee34522f596b0c3ff6778a69db598001。见 plan-artifacts/plan-1324/windows-candidate-1324-v7。

- v2 受检空回包 POST 无法推导返回类型，v3 void 在包面非法，v4 Unit 被 widget MIR 拒绝，v5 str 与 Http.post_json 的 Str 不匹配，v6 起使用实际所有权的原始回包，保同步效果，不做 JSON 解码。AutoUI 5d268b88、c5ad517b 增真实 load_app_in 编译校验，修临时工程根及旧异步签名断言。首次未选 feature 实跑 0，补 feature 后 fixture 错误，修后组测 15/19，4 条旧同步或 None 文本预期不符。修为现行 ~T 和 typed None 并保留请求、空值及解码断言。cargo test --locked --offline -j 3 -p auto-ui-runtime --features ace-bridge,mpv-widget --lib ui::ace_back_api::tests:: -- --test-threads=1 最后 19/19，1,524 过滤，测试 0.08s，总 14.049s。v7 补 Vue view-event，沿用当前 frame 所有权检查。未计为旧候选全量产品重验。
- 从实窗运行命令已验证 stdout/stderr、退出 0/7、历史、脚本、取消和关窗回收。原 GUI 阻塞的 Windows 基本业务取得正证。Vue 生成、构建、浏览器重跑和历史通过。细节见 1336 §9。旧富交互余项、Windows 其他产品的逐格身份与业务核销、复审、合入及清理均仍待处理，保持 executing 3/6。

### 2026-12-12 · AutoShell 跨平台回验范围

1336 T-02 已在 Linux 专用客体跑通真实 COSMIC/Wayland 开发态 merged 命令和启动脚本两窗，详见 1336 §9 记录 gui-e、gui-g。AutoShell cd0d3a2 的命令分流与 Linux 依赖、AutoUI 680fa33b 平台目标、AutoMan afbc917 平台编译修正需对照 Windows v7 冻结输入复核。Windows v7 的 29 入口复跑使用隔离桌面和用户目录，首轮 Todo 冷启动超时保留。此处不计作全格通过。

### 2026-12-12 · 同版 v7 桌面入口与旧 pin 重启

在 plan-1324 使用 verify-v7.py v7 --include-native --replay isolated --target D:/autostack/plan-artifacts/plan-1324/v7-gui/target。安装清单 9ba08fa50d7e52b83ff30c9bcdb5509b8aa3e347c6522a370308a735d893a59d，注册表与实包逐一对齐，按冻结的 32 个产品源和本机原生入口装配。默认引擎未覆盖，渲染后端 tiny-skia，显式 AUTO_SHELL_PACK，逐应用隔离 HOME、USERPROFILE、AppData、TEMP、桌面配置与存储。首轮等待 237.109s，28/29，退出 1。013-todo 在 route_decided 后 326.378s 返回 probe produced no evidence。该轮只证实迁移，不计入口通过。原候选原源独立 --replay retry 169.711s 退出 0。合计可回查 29 个唯一有效入口，逐一复读进程退出 0、engine=ace、all_docked、activate_ok、close_reclaim_ok、isolated_processes_windows_slots 和默认状态未变；有效运行总计 1322.696s，汇总 v7-registered-accepted.json SHA256 4dc683ed2ee4226541ba7b4197f7b62f56de5de6f516b70762cb1bf122f489a3。

A01 旧 kanban 与已存在的 013-todo 去重，固定项顺序 011-calculator,013-todo,015-notes。图标、隐藏项、desktop.conf 同步，todo.initial_view=board，keep=1324 保留，pre-os092.bak 逐字节匹配原始输入。verify-v7-repeat.py 接收首轮实际迁移后的三份文件，切换新隔离 profile 重开，175.849s 退出 0，配置、存储键值与原备份全部相等。默认 desktop-storage.json 最后 SHA256 C4DB2FDB2C0897211468878BEFFE3078D5E253FC00A8BA2FB10841406137BE39。该结果限于注册和迁移，手动卡片、列、Git 看板内容和故障恢复仍须按产品记录核销。
### 2026-12-12 · CLI-SHELL Windows 验收回填

正式 v7 同一 SDK 接收 1336 T-02 的 AutoShell cd0d3a2 最终后端重编，消费副本 SHA256 86a42959e006db58f9167f14a7c370ead83db402e6ab6bfd50b43d0099ca5c79 与输出相同。24 项 Rust 测试通过，默认/开机 GUI 两轮 17+2，原 CMD-12 仍条件排除。四轮独立实窗实查 merged 装载、命令 stdout/stderr、成功与退出 7、历史隔离、启动参数、重跑、取消和关窗回收。缺 DLL、错 CLI 与 Windows 显式 vm 均具名退出 1。Vue + 真实独立 HTTP 服务再跑成功。详见 1336 §9 的 recheck-*、web15 汇总。CLI-SHELL 原先的 GUI 实际业务阻塞已解除；表格增强、抽屉和全键盘的旧交互不在通过声明内。
### 2026-12-12 · v8 联合候选，真实入口与安装

在各自 1324 工作树同步主线，解决 AutoLang、AutoUI、AutoWeb、AutoScape 的冲突。保留正式 provider/scope/sidecar、HTTP 与 merged 的新鲜度断言、APE 外部宿主和共享状态落盘。纳入 1336 的 AutoUI/Linux triple、AutoMan 跨平台修复。六仓 AutoLang dc6dedd2b2、AutoUI a39f20fe、AutoWeb 2fdcb7a、AutoMan 859715e、AutoDown 84f67df、AutoOS 9615c9b（含 AutoGet d601ef9、AutoScape 2442caa）。离线锁定构建工具、CLI、桌面耗时 84.446 / 67.721 / 84.680 秒，均退出 0。候选签章、负控 5/5、man-install.py install/verify 成功，5742 文件，源提交及锁未漂移。install-manifest.json SHA256 9e30752803e68da86bdeb4a9c1f82ed7e3a0720b74d86b2bcfff1f0056250c5a。编译含未使用项、Win32 声明签名差异等既有及待归因告警，不能据编译成功视作健康检查通过。

独立编译 AutoScape，消费副本 SHA256 2cbbfd15e7d970becdfe05fc1a645e5baf8c6b690acf56506b2d1fdc18b06c95。按固定 25 个应用 gitlink 展开，verify-v8.py v8 --include-native 逐应用隔离用户路径、存储和配置，入口集合与 active 精确相等，29/29 通过，退出 0，逐格 receipt 复核，合计 1001.147 秒。Todo 迁移备份逐字相同。汇总 SHA256 ba4a10d021710f2fe1e9f3fe0691b1f4fbf83e758810af8600a436952b5b362f。默认 desktop-storage.json 保持 c4db2fdb2c0897211468878beffe3078d5e253fc00a8ba2fb10841406137be39。只计入口与关闭，完整业务另核。D 盘告急时，核定 windows-toolchain-target 无链接、无活动构建，递归删除被自动审批拒绝，改用 cargo clean --offline --locked 按 auto-ui-runtime、ace-lowering、ace-av、ace-core 四包回收 9634 文件 / 17.3 GiB，不涉及安装件。

### 2026-12-12 · A15 写锁故障与候选升级

- Linux 安装态发现旧 Notes 写锁期间会复用前次请求号，锁解除后仍无法重试。auto-notes 78d2b4a77a9a604708bd6cd4eeda03ebf69538b2 从 gitlink 938760e 改为同一 BEGIN IMMEDIATE 内分配、读回、提交序号。分配失败返回空，保留草稿并允许重试。AutoOS 计划分支 b3b56ba 仅更新 apps/auto-notes gitlink。保留 v8 原快照，受影响 A15 需补新注册格、--source 与联合身份核验。
- 使用 v8 正式安装 auto-ui-tool.exe 与新源码 Git 归档 6b99938985fb9bb477a4918e585a5316c35fd0c827c99914e26b873b5bba6011，原 Todo/嵌套 AutoDown 输入不变。隔离环境 python -B tests/ace_acceptance.py -v 退出 0，791.688s，编辑/搜索/持久化/坏写保护、旧便笺迁移、拒绝 vm 共 3/3，日志 SHA256 a1b73e195004f226d9ad71049a51394df22c38771b207c6cfab5af008af1177f。生成的 auto-notes-b00a1fda-back 经 cargo build --locked --offline --bin 构建 3m28s，退出 0，生成后端有 123 条编译告警。tests/probe/storage_trace.py --exe 经真实服务与静态检查 83/83，退出 0，写锁中读取 17 样本最大 31.1ms，解锁后新请求号，报告 SHA256 0d1fdfcc432fbea67894d2faa8ad4e0b0666b63aedeb253a46ac3947f02841f9。证据暂存 plan-1336/notes-78d2b4a（共同故障），合并前按本记录折叠。

### 2026-12-12 · T-04 Windows 分项复验

- AutoOS b3b56baddb688cd639f54f1cde871e180d3eeb87 相对 9615c9b 仅 Notes gitlink 变为 78d2b4a。stage-delta.py v9-a15 归档 SHA256 5521051cae865bd6f13f5b98938d2c2b87d0ab97f100a54cab990f8bfde6c6bd，注册表相同，复用 v8 SDK/安装二进制与依赖。verify-delta.py v9-a15 015-notes --target 指向计划注册 target，默认 tiny-skia ACE 激活、关闭 117.927 秒退出 0。源文件入口另测。
- v8 按应用归档运行原 tests/ace_acceptance.py。D3D12 首冷 A05、06 各 3/4，120 秒超时，A05 重跑仍 3/4。tiny-skia A05 2/4 帧不足，06 4/4（209.104s）。WGPU_BACKEND=gl、隔离用户和 provider，保留原时限，A05 4/4（12.432s）、06 4/4（175.96s）、07 9/9（13.99s）、08 4/4（23.412s），修正 harness 从 auto-os.tar 取 auto-syslog 后 A09 4/4、11 15/15。A12 1/4，三项原 AV 预期收到 package，待核。
- 首批外部启动曾写入既有 D:/ace-node-desktop/f0-provider-crate/src 下 lib.rs、provider.rs、shim.rs，后续逐案显式 ACE_NODE_DESKTOP_ROOT，既有共享缓存不删。12:30 三文件 SHA256 依次 0CFCC74CFBDE62DD1930FB64325B4E5ED76D010F4B79FCC0CE0430EC2FB2DA4D、EE3B1A6BFC1A341675C7899389E7309EB1D305C402B88ABEFA8901B2B82A5355、24F00098EF960A4C23C4B42FE36D3AD3868D97DF21F08599BB262540DF2C2B7A。
### 2026-12-12 · Clock、Notes 源入口与后续产品

- Clock 的 BridgeEngine::Package 如实记 package，历史组件脚本 1/4 保留。归档 bb8684d01ce415190ad6a050f385947478fb9aa5，经 v8 安装件 9e30752803e68da86bdeb4a9c1f82ed7e3a0720b74d86b2bcfff1f0056250c5a，clock8.py 运行 auto.exe run -r av，启动 4.770s。实窗按钮经 MCP 按下，60000ms 倒计时至 59750ms 暂停，1.2s 后复查不变，继续递减，取消为 0，正常关闭退出 0，全程 13.956s。A13 4/4（1163.952s）、14 4/4（19.911s）、17 2/2（62.972s）、19 3/3（133.291s）。A16 原脚本 3/4，空标题预期 invalid_title 实收空值，单独重跑第一笔 rev=0。A18 1/2，冷启动 120s 超时。
- A15 --source 于 AutoUI 7cf9a5c1。原组件准备漏经 store 导入的 back.api，修正后 AV 后端误处理 api: rust，补 checked provider。开发树混用不同根产生 links 冲突，初次 SDK 副本缺服务清单，补全 v8 安装 SDK 与原收据，应用为 78d2b4a。cargo test --locked --offline -p auto-ui-runtime --features ace-bridge --lib plan1273 8/8，过滤 1527，79.488s（另等 72.422s）。例程 SHA256 5c191143b13698e8a55eecc4a11110507d186c36139b2a5d99a4b7428d0ab56a，额外尝试 send 给根组件的三条子消息失败，exit 0 不计通过。按原 1273 P105_MEM_BACKEND=1 ace_node_desktop_window --source src/front/app.at --instances 1 --hold-ms 25000 --min-frames 12 --evidence source6.json，exit 0、package、49 帧、errors=[]、Notes/Pinned、merged 零 TCP、backend_wakes=2；storage_schema_init op=repo_list_active schema_v=3，真实 inbox.db。收据 SHA256 0fe21be9f5d24724f5436f21edd7e4b8ff3f86d15f5c184ff39091b7f7b6506b。无 pac.at 的 notes_store.at 单文件 exit 4，missing back/api.at。上述例程使用 v8 SDK，7cf9a5c1 尚需纳入发行候选。
### 2026-12-12 · T-04 业务续测与 Windows v12

- v8，suite8gl2，隔离状态和提供者，OpenGL。A20 9/9 38.638s，A21 4/4 41.751s，A22 4/4 436.322s，A23 4/4 16.619s，A24 4/4 27.268s，A25 4/4 234.582s，A27 4/4 45.041s。A26 1/4，提取夹具缺 auto-get，fpack 组装失败。A16 初次 3/4，invalid_title 为空，单例复跑未推进 revision。Calendar 51155843 改以 await-click/await-type FormTitle 等待实际绑定，替换旧下标与固定 tick，保留原超时和断言。cal-await-1 定向 1/1 163.69s，AutoOS a0ed5cc。
- A18 1/2，120.557s 与 120.271s 两次超时。first-independent 仅延长诊断进程到 600s，178.86554s 退出 0，三条 books/library/catalog GET 均 200，Cargo 增量 0.47s。复跑原门仍 120.253s 超时，不计通过。
- AutoUI ae77a0c2 汇入 1336 共享宿主回收，AutoMan 92a1acb 和 AutoOS b5a18a3 对齐 libc 锁，v11 5749 文件校验通过。auto-scape 独立 Cargo.lock 同步 c53af8d，AutoOS 4b9448dd11a3f8770720bfa902e373d018bfc1c6。v12 AutoLang dc6dedd2b2，AutoDown 84f67df7，AutoWeb 2fdcb7aa。tool/cli/desktop 构建 65.628/42.858/65.002s，stamp/negative/install/verify 均退出 0。5749 文件，install-manifest.json SHA256 654fb29d70cea0fdda72f3dfa48a46031c8afb87cc18610c176108bcf6460892。仅为在途验收，尚无最终同源结论。

### 2026-12-12 · 用户冻结 Windows v12

- 固定 v12 原件，停止滚动换包与主动同步无关主线。只修阻断验收的缺陷，增量独立标记身份。单 App 只复验该 App，共享变更按实际触面复验，输入和判据不变的收据复用。确需更换基线先交用户裁决。原安装包和哈希按用户要求保留，已登记 .retention/policy.json 的 frozen_baseline。D:/autostack/plan-artifacts/plan-1324/freeze-v12.json 内容 SHA256 498d1ee9063100a48408adf8309700660831163e9899489d3aae901dc8242c54。candidate 4 文件 465285739 B，install 5750 文件 571853336 B（含清单自身），构建收据 12 文件 1614088 B，应用源归档 32 文件 410583040 B。AutoScape 本地构建 exe SHA256 b05c88bc3ed42cd53670cd1dbdacc4112757e8d878effe71dc5b3c87c9601c4a。
- python -B verify-v12.py v12 --include-native --target <组>/targets/registered-desktop-r，首轮 28/29，os-config loader_entered 后 187.359s 报 probe produced no evidence，退出 1。相同安装件、输入、420000 ms 探针与 455s 外层限时，仅 os-config --replay os-r1，隔离配置与提供者，14.000s 退出 0。合计 29/29（含 native）。逐入口核 dock、激活、隔离、关闭、默认状态哈希，不推断完整业务。
- suite12replay A26 补解同版 auto-get 归档 06d882cd7253e18dd6db249a3ff7b3c344b55cccb0b67fe093f76fee3023c795，原脚本 4/4，32.975s。A18 1/2，120.72s。A16 3/4，240.919s，编辑态未更新标题，旧版迁移、非法和未授权写、旧引擎拒绝均通过。

### 2026-12-12 · A16 测试增量

- Calendar 37d88a34f9f96bcd159c148b3b97c6bd6a3f1bb4，仅 tests/ace_acceptance.py，SHA256 42a00f1e2507ecc3820acae25c640a013c5ef2ccbfd0dd52273f0fcc6a5379b7。原应用及运行时未变。闰日事件创建、双实例重开编辑、跨月及删除脚本改等实际消息与 FormTitle、FormNotes 绑定，保留原断言、时限与输入。v12restart A16 单例 1/1 244.108s，合并 suite12replay 其余 3/3。
- 仅清理 D:/autostack/plan-artifacts/plan-1324/windows-toolchain-target，核原路径、CACHEDIR.TAG、活动进程无占用及 wt-guard clean。cargo clean --offline --locked --target-dir <该绝对路径> 删除 87608 文件 37.8 GiB。v12 原包及收据独立保留。

### 2026-12-12 · 冻结基线的桌面与产品复验

- v12 的 A28 首次重放有来源问题，.d 指向默认检出。显式设 AUTO_LANG_ROOT 后 os-pinned 13.909s 仍复用旧 DLL 990305b5c0aafed56cbe3ece422ddc8cbf93d8ecadfc95137617980ca3afbb20，两次均不作为最终签收。以同版归档隔离组装并钉 dc6dedd2b2，verify-v12-os-staged.py v12 os-config --replay os-staged 退出 0，162.787s，复核 .d 与 Cargo 依赖。合计 28 + 1 个入口。相同源编 server --locked --offline 145s，原 unused import 警告仍在。DLL c2cbf29c050e4cf3b4c7c89bdefb9ec6b1bd6f136feef4fdfbdd1382854139ea，server d20974844ad9d0bd0ae7a86122758bbc0c80a91cd18e50ba0870692941a02a24。
- os12 原脚本 3/4，split 单测也缺 checked-desktop 代理日志，实际后端 form b 进程内注册。仅测试增量 AutoOS-config 1bfcd8d（基线 1afc719），SHA256 3e3072682542331a75f7447679433ad70efb7b6f5361cfbf06c771c3aa81062a。代理路径保留两项原断言。DLL 路径两次启动与独立 daemon GET /api/modules 逐项比较，9 个唯一模块、可用选择动作、当前模块和页面一致。首轮新增检查误把第二轮故意非法主题当异常，修正后首轮要求无错，次轮保留 Invalid theme mode。os12-r2 merged 4/4 32.888s，隔离写入、重启、非法变更字节保持、VM 拒绝与回收均过。
- siblings12 OpenGL，A02 AutoMusk 4/4 67.814s（真计划编辑及重启、断线重连、双目录），A03 Jade Garden 4/4 51.807s，A04 Terminal 3/3 8.379s。A10 初轮缺 bps.navigation.filetree.tree_util，0/4 9.205s，补同版 auto-edit/specs/stylekit 与 auto-lang/packages/blueprints 后 jade12 4/4 76.832s。
- A18 v12restart tiny-skia 120.527s 超时。AV 诊断三条 GET 200，原脚本热重放 2/2 97.144s。python -B products12.py cold12reader A18 用全新隔离目录，OpenGL 原限时 120s，2/2 108.016s。超时根因未定，不据此承诺时延稳定。

### 2026-12-12 · A29、A30 的原生测试增量

- AutoGet d601ef964c 的 service 与 CLI --locked --offline 生成 SHA256 f8a3b723a04910d66cd5a50bcf047ff949e840bb00297a0af3666ac6d9b286b2、79f8c92701fdab7c635529121871a28f766e46fa3de0083f813177a021455346。get12 A30 原套件 3/4 101.57s，双消费者冷启、任务重开、主体与凭据拒绝、VM 拒绝通过。托管子测试口径要求预构建，实际每次启动调用 Cargo，父 90s 超时，延长诊断 360s 亦不足。诊断含离线 gimli 解析失败，补源后 --locked --offline 独立 release 用时 589s。原命令 get12-r1 再超时 90.423s。核对进程树，正式 v12 auto service --server rust -B 12558 生成并启动同一代理，GET /api/dc/health HTTP 200，实际进程 29540 SHA256 8fc6caf3d45668a93617c44c3c608319e7dccaea3f5a8b8e76f19817559e949b，已回收本次进程。
- AutoGet 0b49579 仅扩展 tests/test_hosting.py 预构建模式，未指定时保留 CLI。指定 exe 必须匹配所给 SHA256，缺哈希和错误哈希均在 Popen 前拒绝。get12-r2 原外层限时、原业务断言，1/1 13.302s，子进程 failed=0。仅替换托管启动方式，未认定逐次冷编能满足 90s。
- AutoScape c53af8dc，预备使用 v12 原 exe b05c88bc…，集成测试以同源专用 sc12-target 执行。sc12-r1 空 provider 拒绝；先 --prep-only 后 sc12-r2 2/4 584.295s（链接、Gallery）。下载交接因未配置隔离策略仅 1/8。用同版 AutoOS scripts/fp_provision_downloads_policy.ps1（6ff26af7f2b0dbac62f98226017ee15654abecba7366118599bde139dcb94f26）在隔离 profile 配置，sc12-r3 原下载测试通过 34.757s。
- 合成测试旧 DesktopSession、broker_client_content、build_dynamic_component 已退役。AutoScape 5ce4c9b 仅测试改用 RqServe、adopt_one、DisplayList v2 和 Win32 隐藏容器中的原生子窗。sc12-r4 1/1 41.116s，核真实 RQ 标识、遮挡、焦点、IME 消息、缩放新帧、菜单、最小化、关闭、EOF 及桌面 WebView 外部表面缺失负控。测试 SHA256 121744cee50be825efa6d2faf5fb4509f571389bbc65d6a3c670369e5f0665b7，提交前仅修订注释。工作区不可见用隐藏和恢复子窗验证，未声称完整桌面工作区切换或实际网页合成已支持。

### 2026-12-12 · A18 EPUB 后端与冷重开

- cold12reader 在 v12 SDK 实际生成 auto-reader-585d092a-back，cargo build --locked --offline 27.09s 退出 0，既有 PDB 文件名冲突警告和 28 项生成代码警告。后端 exe SHA256 1b0a89efe03c86af5fc3eb7132e2aa99b51c3f92d3f438f3f30cfbee114237f7。tests/epub/verify_epub.py 原 SHA256 ba3595ed703bd6cb13bbd1a24480e094c91cf6020a8f4367c7599bee3db9529d，临时副本仅改变端口，禁用脚本自启动旧引擎。
- 初次探针误判空书库 version 字段，第二次退出由探针终止。epub12-r3 配置独立服务和状态，原 22/22。中文书籍、图像标记及媒体 URI、两章正文、目录、段落进度、重复和强制导入、非书、缺容器、空 spine、超预算及越界检查。另以真实 HTTP 写中文批注，POST /__auto/shutdown 202、exit 0，第二进程换端口同数据冷启，逐项比较批注及第 2 章→第 1 章正文一致，再次 202 退出 0。该记录为 HTTP 业务，未将脚本 profile 名 vue 计作 UI 操作。

### 2026-12-12 · A18 公开命令增测与相对 URL

- 补充真实窗口检查时，rd12-ui1 超过外部探针截止，rd12-ui2 在内部工具中书库 GET 均为 200，出现两本山月小说，但脚本作用于根会话，子页 CardClick 没有触发，96 帧后失败。rd12-live1 未带 notesfp 依赖，随后核对 auto-notes 78d2b4a 的归档并补齐原始五个组件文件。rd12-live2 隔离目录下 sccache 无配置路径，后续仅该进程关闭 RUSTC_WRAPPER。rd12-live3 使用 v12 正式 auto run -r av，merged，184.257s 启动，书库读取失败，两次点击 RetryLibrary 令 load_epoch 1→2→3，visible_n 仍为 0，q 退出 0。rd12-live4 启用请求记录，只有 /api/books 200，工具先退出后控制脚本写 stdin 报错。窗口示例书不计真实书库。
- v12 AutoMan 92a1acb 的 cmd_run.rs 将 pac.at 开发端口 17825 注入 AUTO_HTTP_PORT / AUTO_HTTP_BASE。相对 URI 在 checked session 判断前被改写为绝对地址，绕过进程内 handler。只在 AutoMan 专属分支修改有 src/back/api.at 的受检桌面场景，保留显式 CLI 端口、用户环境和普通服务默认值。未替换安装包。按锁定归档逐文件核查，A17/18/21/22/27 有直接 Http 调用且带开发端口，作为公开入口定向核验对象。
### 2026-12-12 · 受检桌面启动器修复增量

- AutoMan 377830b 单独在 cli-relative-url/target 构建，五仓其余源码保持 v12 input-revisions。cargo build --locked --offline -j 3 -p auto --bin auto --features mpv-widget 303s，沿用三项原警告。增量 auto.exe SHA256 3a8581e5002eacf13f313ad13a959f25a89b7ffc1ce4b0c2b54910aa6c38ed43，v12 原件 20e3591c98aaf3bad59006cae737a50f076e6b9edc20cfaacdaa319216179f53 未覆盖。通过 AUTO_UI_TOOL_BIN 绑定安装件 d207573581e5a15a6bf58710e4475a8dd95be113dd5f88f17beb679d345960a5。端口优先级单测通过，28 其他项未选。
- 追加验收 deltaApps.py 用同一归档中原 ace_acceptance.py 正向业务断言，单独将启动命令换为公开 auto run -r av，给带生成与编译的外层进程 540s 截止，原脚本、帧数、业务时限及原 gate 记录不变。A18 书库与目录 195.923s，A17 注册校验交互 50.991s，A21 真 mpv 播放拖动暂停回收 9.954s，A22 收藏相册及子目录 98.223s，A27 CSV/错误恢复/保存/SVG 35.365s，五项均 exit 0。上述时间包含额外启动成本，未作内部工具性能成绩。
- CLI plan005_av_ui_cli 原 3 项中 2 通过，merged 实际 Value: 42 但仍查已删除的 back-proxy REQ 调试日志。改用声明和请求 GET /api/ping、开发端口 0、真实 Ask 状态及仅后端改变的 42→73 帧验证，保留零 TCP 拓扑、无独立服务和两个 PID 回收断言。与 AV split、A2R split 缺工具诊断复跑 3/3，4.95s，提交后 5.17s，10 项未选。首次 CLI 测试有读取用户默认 AutoMan 配置的日志，后两次隔离 USERPROFILE/HOME。

#### 12-12 A18 桌面增量与 EPUB 表面核验

- v12 AutoReader 1a43f34942 + CLI 377830b，rd12-delta1 merged 实窗 MCP 从书架 2 本中打开书，目录和“重开读回-1324”批注可见。翻章序号变更但章节标题未更新。Reader 侧将前后章动作交由 SelectChapter 一并更新，rd12-delta2 显示 第一章 山月 → 第二章 心底事 → 第一章，50% → 100% → 50%，后端收到 goto 0、settings、goto 1、goto 0。两次 q 关闭 exit 0，首启 179.572/191.026 s，总时 501.660/268.422 s。
- 正文未显，原工具无 doc-surface。用原工具同源增开该 feature 的独立调试产物 aa84a116532da096ec2630eb8c3597c66684c92abc649b137bb1b636b671f650，Reader 后端及静态页修正 split 地址前缀。rd12-delta3 混用仓库路径导致重复 links，delta4 显式固定 v12 SDK 后 177.076 s 启动，413.565 s 正常退。原生宿主页、引擎脚本分别返回 2903/51699 字节，EPUB HTTP 200 application/epub+zip 1948 字节与源 SHA256 bfdab693377e59a55d39a8575b748c5c73172fb7ee2f5d97011168629662b218 一致。尚无 doc-surface 投影日志，未计正文 PASS。打开会话时另见被捕获的 str + NoneType 异常，待定位。


#### 12-12 A18 真实正文与关闭

- 在现有 v12 工具源码的 Windows checked package 通道内接通 doc-surface。分离请求使用受检地址，合并请求经 WebView2 本地协议从当前实例的 FileBackendSession 读文件和命令，零 TCP。页面离开释放原生表面，会话仅保留弱引用。安装包原件及两只工具哈希不动。
- rd12-delta5 --no-merge 工具 ae5810f83c222210bf5bddab455734a0fb8c620dbdc8f39b97276c3f1d65b53e，182.895 s 进入，281.836 s 退出。Windows UIAutomation 限定 Reader 自身 WebView 子窗，读得“山月不知心底事。”“水调歌头，明月几时有。”“第二 chapter 内容。”，均 IsOffscreen=False。MCP 下一章/上一章核标题、序号及进度，目录见两章，批注“重开读回-1324”，命令队列 goto 0/settings/goto 1/goto 0，q 正常回收。
- rd12-delta6 开 AUTO_UI_EVIDENCE_PATH 保存首帧即退，delta7 创建正文后进程先于探针结束，写 stdin Errno 22，两轮不计业务。rd12-delta8 auto run -r av 默认 merged，工具 eba3e5e6f25199b362a571b37f617d7f101716c2987659149784625751b76a82 显式记录 in-process backend, zero TCP，187.690 s 首启，227.426 s 退出，重复上述实窗正文、双向翻章、目录、批注与命令断言，business=true、closed_normally=true，无工具进程残留。同源将 feature 传入工具默认 ace-vue，原构建参数 auto-ui-runtime/mpv-widget,ace-vue --locked --offline 编出相同哈希。七次被捕获的空字段异常另用带行号的正式生成后端 d73b1a0ddbfd73937e43ee07e30b723962ff13b66122a34dad40a57686c09031 隔离定位，GET progress 中 layout/theme 缺席，读旧档每次产生两条，继续核其余来源。


#### A18 最终增量 · 2026-12-12

- AutoUI 6528393f、AutoReader 970d04e、AutoMan 377830b，v12 原件未改。去掉 AUTO_READER_ENGINE_ASSETS 测试覆盖才暴露缺陷，rd12-delta9 返回 file not found under root。受检运行位于 src/front，默认资产探测兼容仓库根和前端目录。旧进度缺 layout/theme 时 get_reading_json 取值两次抛错，legacy_values 另读 layout。带行号后端分别复现 progress 2 次、prefs/reading 3 次，与打开书时三次读进度和偏好共 7 次一致。对缺席字段显式判空后 rd12-delta10 merged 184.455 / 223.921 s，rd12-delta11 split 125.764 / 166.150 s 均实窗读正文、翻章、目录、批注、退出通过，TypeError 0，未设资产覆盖。auto-ui-runtime --features mpv-widget,ace-bridge,doc-surface --lib 过滤 doc_surface::、plan132_package_view_defaults_tests 通过 11/11，1537 未选，含最后一个挂载释放测试。
- epub12-post 原 22/22 后观察到另 4 次写入缺字段异常，trace 指到 put_reading_json 的历史可选字段。修复只涉及该写入处理，未变更分离通道。rd12-delta12 原公开 merged 启动 156.479 s，总 227.615 s，重复实窗业务与退出通过。由其生成工程 cargo build --bin auto-reader-75434ee0-back --locked --offline 14.99 s，SHA256 8333ab8187b9861a9c2d4a5ca14f5dda0ca89d1227534a85f7f024469ef30d21，原 verify_epub.py ba3595ed703bd6cb13bbd1a24480e094c91cf6020a8f4367c7599bee3db9529d 全部 22/22，旧态批注和两章逐字重开，两个进程 shutdown 202 exit 0，TypeError 0。原生成后端 28 条存量警告保留。工具测试与实窗阶段均独立存储。

#### V-04 · 冻结包重装和恢复 · 2026-12-12

- Windows 源按 v12 安装清单的五个 SHA 分别提取到 plan-1324/restore12/source，核对 Git 与各锁，使用其中 AutoMan 92a1acb 的 scripts/man-install.py。仅消费 v12/candidate 原三件与原终端文件。历史安装为此前 v8 的独立副本，5742 项，清单 SHA256 9e30752803e68da86bdeb4a9c1f82ed7e3a0720b74d86b2bcfff1f0056250c5a。首次沿用未标注返回类型的旧 relocate-probe 被 ACE 拒绝，明确 main() int 与 return 0 后仍断言真实 stdout 为 relocated。
- python -B restore12.py run2 退出 0，install --fail-point swap 注入失败按预期退出 2（22.89s），原清单字节未变。升级、重装各退出 0（20.34/18.75s），各 verify 5749，rollback --backup-root 退回 v8 再恢复 v12 均 0（7.44/6.99s）。六轮 verify 与实际 auto.exe 执行均通过。新安装清单 32bb711ff42108fef7802689958b8dee178fdfae09f07f5f21b4ec7db841ecf2、25ccc221409aaaf97d5cd4eb94fc66d0cb8408ee000604f4947a17a1e7550f5e 与冻结清单仅 .man-staging.marker 交易记录不同，程序、SDK 等其他文件及来源逐项相等。
- python -B corrupt12.py run2 退出 0。单字节破坏隔离备份 auto.exe 后回退被拒（2，changed=['auto.exe']），现用版本 verify 与执行通过。再次双向回退，隔离用户目录的中文和 emoji 样本 SHA256 8937f6754f5182fc97a889f5bf6e6de54297ad759b757e1302341c12394deb9f 保持。两份日志 SHA256 依次 b84c5e836c1c98bd866ef3d767323949aa5276ae6c49c60d8ca733784a807ab6、b4a7a94fa15cc0201d6fb362d4e62143a802b0cae100ce1f623171ebb45338e5。v8 同属 ACE，此处只证明历史包事务和恢复，未声称执行旧 VM。

#### T-04 · v12 入口判据对账与 A01 看板 · 2026-12-12

- python -B cross12.py 生成 cross12.json（SHA256 aa4905963988b2e97402ada39296d03194af34a943e4e3b29ad888b34551ed6c）。按注册表、候选源码与真实结束的测试行去重，27 个应用累计 123/123 个具名用例有绿灯，含 A16/A29/A30 早期失败同名重放。A12 另见时钟真实计时、A15 另见 Notes 78d2b4a 三项。此为证据库存，跨版本部分仍需结合影响核对，不替代 AutoEdit、A01 和外部消费者。
- v12 既有 Todo 生成工程 auto-todo-7f220222-back 以冻结 SDK cargo build --locked --offline 退出 0（50.81s，生成代码既有 5 警告）。后端 EXE SHA256 edad7edfba66dff7275a98dac0fad81af348d9a8b17c380db33e999cc50c57e5。python -B kan12.py kan12-1 仅适配启动回收并核对 PID，沿用 verify_kanban_migration.py 的 api_battery，15/15 通过。真实 manual.template.json 五卡字段顺序、重复/变更导入、非法与冲突回滚、五种 Git 状态八卡、跨仓 ID、归档移动、OS 路线 228 节点 13 边、缺失与空、四种只读写入拒绝、故障无半提交及重试一张收据。
- 隔离解包校验 auto-todo.tar 与 v12 原工具 SHA。kui.py r1/r2 选择手工看板。klive.py m1 1 经 auto.exe run -r av 实窗，route.jsonl 和 topology 证实 ACE/AV merged，run_vm.rs 的 X9 旧字样不作路由依据。MCP 核对原五卡顺序，点击文本节点遭拒后命中真实 onclick 容器新增“VM手动卡-新增”，列表与详情一致。Git 面有只读标识且无写按钮，Drafting、Executing、Plan 树和 102-draft.md 来源（SHA256 73edec6007d67fbdeed3f64d30d5e321901ec3ea27bd44e5d51498675ae0a737）一致。输入 q 正常退出 0（163.76s）。重开 m2 首帧之前快照报 No UI available yet，进程正常退出。kreopen3.py m3 1 仅对该就绪错误短轮询，同一数据新进程，工作项 6、手工卡标题逐一恰好一次，REOPEN 6/6，q 退出 0（77.84s）。

#### A17 后端与登录增量 · 2026-12-12

- 以 v12 的 Chat 3b433f53ff95ea19299236d27e1a88182c2c6cd6 为准。直接平移生成工作区导致 AutoWeb 相对路径失配，按原目录深度复制，cargo build --locked --offline --bin auto-chat-3c22f069-back 退出 0（19.86s，生成代码 3 条既有告警），EXE SHA256 1e62a49c1b6a1be25813875cd4c35659c96c2ffbd1376e3d1678ec0e4d955207。首次无服务配置时管理关闭返回 404。chat12b.py r2 指定 development 配置及隔离 CHAT_DATA_DIR，经实际回环 HTTP 验 PID，一端两会话、双向中文引号和 emoji、重复发送同一条仅落库一次、会话隔离。关闭 202、退出 0、端口释放并确认断线。新进程恢复两段历史，续发只改变对应会话，再次关闭成功。
- v12 的实窗原测试只点空名字。本轮 MCP 输入姓名已派发，注册仍提示“请输入名字”。补显式 oninput 后数据库确有用户，DoRegister 在显示前触发 DynTypeMismatch，定位两处将字符串 send_nonce 直接作布尔条件。auto-chat 7849a0a 仅新增登录输入回写、空串判断和注册正例。应用归档 SHA、差分前字节与 Git 基面逐文件核对，原包不变。
- chatGui7.py r7 复用 AutoMan 相对 URL 修复增量 3a8581e5002eacf13f313ad13a959f25a89b7ffc1ce4b0c2b54910aa6c38ed43 与 v12 原工具 d207573581e5a15a6bf58710e4475a8dd95be113dd5f88f17beb679d345960a5，auto run -r av 实窗注册成功、进入聊天、q 退出 0 并回收 MCP。关窗后另一测试用户向原用户发信，核持久化，关闭服务，再开同一数据经过三轮轮询，新窗未显示原身份或迟到消息，正常退出 0。result.json SHA256 126aecd88d33c684a97d3794893b2a98fa11c8c2bee2568edec2e8b56b9091da。chatProd.py chat12test1 A17 原入口加注册正例 3/3（61.579s），收据 SHA256 6f829cab8b61ea03a623dfd72571c21c066c53bb02524a4837ebb641a2d4a7d4。

#### v8 对 v12 的适用性、A05/A06 追加业务 · 2026-12-12

- impact12.py 遍历使用 v8 业务证据的 19 个归档前端，按 7cf9a5c1 的同目录 use 规则区分间接 back.api。A06、13、15、19、25 的 app.at 及 A24 三个子页有间接导入，A20 只命中 references 旧示例。逐看主入口 --internal-vm-exec-ace → run_vm.rs::resolve_ace_desktop_package_plan，有 pac.at、同目录多单元或 back/api.at，直接 run_ace_node_desktop_app_entry_with_access → load_app。单文件 run_ace_node_desktop_ui_with_access / load_source 的分支差异不影响这些包入口。单源 Notes 有独立 7cf9a5c1 收据。仅此导入变更不触发全量重放。其他实际增量、公开 CLI 检查单列。
- v12 原工具和各自冻结归档，moves12.py moves12 A05 退出 0（11.067s，28 帧）。种子 12345，独立按 Fisher-Yates 和递推式复算最后种子 214，牌堆第 1、16、17 张为 32、34、39。三实例点击与自动移牌，非法牌留原处、合法 A 入基础堆、撤销后回到原 A，步数/库存/选中牌 ID 分别 1/23/32、18/7/34、17/7/39，与原套件重启同验。该产品计步，无独立积分。日志 SHA256 2128fc76da2cde65f6625ddbcec9926a09a6a9660fce767bdee953bf1e1f91ea。
- A06 原脚本已验移动、旋转、软硬降、暂停和记录。piece12.py 首次消 1 行得 208，额外直接读取 st_board 时未导出数组，探针 KeyError，未计通过。fall12.py fall12 A06 退出 0（60.906s，92 帧）以公开动作验盘面。T 左移三格、I 原位、T 右移四格后满行，分数 3×18×2+100=208。下件方块分别落在左右残格及中间空位，分数 242/244/242，四实例均 1 行、失焦后 paused，Tick 后状态与分数稳定。日志 SHA256 871bf2c22d699e52664a71746d0cc470f709eda57afee5d6f463fd72a11d1fe3。未声称导出原始棋盘。


### T-04 A25 v12 只读数据库复核

- Database 45e33c042331683399b24095271a9a21b4d714f0，归档 09624f54280a8eeb5a1bf23b38c2335ff6023b07d541ceaa24871a9b9b2339f4。沿用原 4/4，增跑 db12.py db12 A25，v12 Tool d207573581e5a15a6bf58710e4475a8dd95be113dd5f88f17beb679d345960a5，退出 0（107.444 秒），三次 package。缺表 SELECT 获 no such table，DELETE 获 not_readonly，重新打开并按 id 查询成功。每次从独立只读连接核 Alice、Bob 及文件 SHA256 1c0cc53e55d967275e0f3c1ae52957769980b7553a50fcee1494398f0cb47169 不变，关闭后改名成功。日志 fac88fa0a17344766c82263d48f6569159946593c969018a3995bb46788db459。
- 对照该产品 docs/specs/database/basic-capabilities.md 与 standalone-native-acceptance.md 的只读边界，SQL 报错后检查文件无变更、旧库可重开。写事务回滚、连接历史迁移无产品入口，列原合同不适用，未计作成功执行。


### T-04 A14 查询并发与 v12 三项增量复验

- Weather 44d3f73 首测 wx12r1 隔离 HOME 后未显式传 Rustup 根。r2 只查 texts 漏取 labels。r3 东京先发、巴黎后发，后者在 2540ms 派发，3228ms 东京返回抢占六个数组，巴黎 3455ms 终态 Conflict，输入巴黎仍见东京。r4 仅在 wait 后比较查询词，续跑读旧模型，仍红。r5/6 嵌套对象未见结果。bdbc070 用同一列表承载当前查询、错误或候选及其坐标，修改输入立即清旧结果，AddHit 只接收当前结果。r7 并发复绿。
- wxfinal.py v12 wx12r8 原 Tool d2075735，退出 0，48.516s。预报离线，地理查询联网。仅子进程使用本地返回 503 的代理，观察到真实 geocoding 请求、界面无结果提示；撤掉代理重开同一数据，再搜东京成功。相邻两帧请求，4263ms 东京起，4481ms 巴黎起，5130ms 旧请求在 search_hits 一处被 Conflict 拒写，5354ms 新请求 Ok，仅巴黎。再搜东京，添加 35.68_139.69 并重开读回。wxprod1 原 4 过、联网项因隔离环境未转发开关跳过；wxprod2.py wxprod2 A14 显式传 AUTO_WEATHER_TEST_ONLINE=1，5/5（28.524s），回归要求确实重叠。日志 fd8ad80c949529fec826213ab0f86ceb1429f93bda915b5a119de4ce80b1e4ce。
- desktopDelta.py v12 014-weather 017-chat 018-book-reader --replay scoped1，退出 0。冻结包哈希、注册表、三份归档及增量父提交核对，逐文件补 Weather bdbc070、Chat 7849a0a、Reader 970d04e。原 ui-desktop.exe 默认 ACE 真实派发、停靠、激活、关闭和隔离回收 3/3（14.598/59.180/112.276s），默认状态未动。增量表 SHA256 3931a4657c6a759a9fdb27a9ff8bd9dd0cd5a695f7777b40332e540af64b0246，摘要 3186dc802729fbc64c33a6b3fd57c0e53846d4571089129da15575381a3c7f43。Reader 暂存工作树已不在 Git 登记，增量分支仍在，使用 git show 逐文件复原验收，未动 Reader 012/014。

### T-04 A08/A09 桌面实连增量（v12 不换包）

- 原 4/4 各自只覆盖独立窗口，Stage 3 宿主未接注册表和系统日志。AutoUI 5d6ddebd、Launcher 7d20c1e、AutoOS b3b489d 按窗口继承管道，仅在 028/039 启用，日志按 dirty_seq 全量续传，启动仅接受桌面可见 ID。初版宿主编译 E0277，工具 stdin 竞争，脚本遗漏引擎、仍有演示链接、旧状态不发命令均已定位。复用退出监听并按已提交状态帧派发。desktop_host 定向 4/4，含非法命令。locked offline 工具与宿主末次 27.45/25.20 秒，既有警告库 316/314、工具 25，改动处无新增。新文件 rustfmt、git diff --check 通过。
- surface-app2 两套原入口各增 1 项，5/5（31.375s）与 5/5（8.632s），覆盖来源错误恢复、重复选择、暂停补收 401 行窗口仅显示末 400。原 v12 auto.exe SHA256 20e3591c98aaf3bad59006cae737a50f076e6b9edc20cfaacdaa319216179f53，限定两窗的增量工具 8a90ce0b3bc84b9288b5bdc5b5fd1e308d193f9bfd1b8615dd0c4b80451faf3e、桌面 f7d26687da18a4b97e759a6507297d3e2d9017783d382ac8a15f01e05197c9ea。
- deskSurf.py ds1 真实注册派发均 exit 0。028 两次 calc 搜索选择触发两次 011 请求、只派发 PID 43868 一次，16.63s。039 读取真实宿主 1 行、无 mock、暂停恢复，7.57s。surfGap.py pipe 另经相同工具继承 stdin 注入序号 1/2、中断及坏帧、48/49，选中 “01:02:48 warn OS resumed 窗口”，n=1/2 errors=[] exit 0，收据 SHA256 4aa3b73ec6aacf28fee9c52a34472108ab56a958e791053c62c75a8a3d95a526。此处验证管道内丢帧续传，父进程退出后以重新开窗订阅。
- surfReopen.py ds2 单窗未满足隔离判据，ds3 加 011 对照，028/039 各 2/2，PID/HWND 独立、激活复用、关闭回收和重开 generation 2。收据 SHA256 a0d58d42ffe7cda18f8a49a2a8b58f49203bc9c3eac19d416217f174a6e28c27、3d8726136d92b56efb131c12158f8180dd9d3809f99da2a78d67498b1c3d9664。

### T-04 逐项补测 A21、A23、A24、A27（原 v12）

- 隔离归档入口、AUTO_VM_STORAGE_FILE、用户配置和 provider，工具 SHA256 d207573581e5a15a6bf58710e4475a8dd95be113dd5f88f17beb679d345960a5。A21 music1v12 两个进程重扫同一中文目录，两次恢复 2 首实际 WAV、下一首 index=1 / _beta，各一次创建与销毁，退出后目录可重命名。rc 0，20.254s，日志 4bb721b0c69a76cf771327c5d65e2d428433c21416c1cdfd5a1e9030923dc878。恢复的是目录曲目列表。
- A23 paint12a 同进程 Save 成功但退出重开 Load 报 no saved canvas，盘上只有窗口高度。AutoPaint f1dc351 用原生显式存储绑定回填 v2 与迁移用 v1，画布只在 Load 逐格校验后修改。paint12b 复测重开 loaded。paint12c 原 4 项和新增跨进程像素验收 5/5，29.413s，rc 0。第 0、255 格着色再撤销，全 256 格与独立预期相同。重开导出中文空格路径并解析 SVG，坏导出保留工程，破坏末格后 Load 拒绝且当前第 17 格保留，v1 只读迁移后 256 格相同。app.at SHA256 ba99224536f7237f38cafcc35bf946c39264be73ecbcdf76b6d928113a36e0e2，日志 1c9a1df4fe9f4f6007b0001f6d4d9766a3cb175883622a178e9d79d8f6138038。
- A24 mon1/3 持续运行且有 Pause、Play 脚本，36/76s 截止 script_settled=false，帧 299/657。mon4 在脚本最后暂停，实际无自动 Tick，判据拒绝。分开验证自动计时与图形数据。mon2v12 自动 Tick 9、sampleSeq 10、20 核、Windows、性能页有实时 CPU 37.4% 与内存 22.6/31.8 GB，22.422s。mon5v12 另对相同速度、性能页、暂停与恢复显式送 Tick，序号 1→2→2→3，CPU 折线不同且内存折线有值，11.816s。两个进程均正常退出，日志 f149d0607cac9e983d067aa1b834263866afffc6185b579356226e914be2c192、0defe13b9f7a10662be75680563da6ce45c97a1b2275efae221bd0df3d68f3d6，双实例另见原套件。
- A27 chart1v12 按原销售表载入，选 Revenue 再加 Cost、取消 Revenue，保存重读 value_cols=[2,-1,-1,-1]，导出并解析 SVG 图例 Cost，chartReady=true、statusErr=false。exit 0，27.467s，日志 e63b2049b78f6f4f4960c1ddb5938a1ce475c52df183897f42e440139466c68b。坏 CSV 和源文件移除后重开沿用原入口。

### T-04 A22 与两项增量注册复验

- photo1v12 在同一存储中首启设置两列、切换明暗并收藏，退出后四列重开显示 0 项，缺少 photo-gallery.favs。AutoPhotos c152385 采用原生偏好绑定，恢复时与当前目录照片对齐。photo2v12 同样输入重放，两个进程均显示收藏 1 项，保留旧 shell.theme 与旁键，exit 0，77.568s。photo3v12 原测试加新回归 5/5，328.143s，含既有坏图恢复、切换、空目录和双实例。缩放按产品 SetDensity 调整网格列数。app.at SHA256 a84ed11eb4eb44c061f6805bb74709e2046b2abb61ed9948421f7ae2a4e5b362，日志 8585c256431a3c48b4cf88e8fa4b52b970e3a783c2219bd4d568f8d13bb6b821。
- desktopCanvas.py v12 029-photo-gallery 031-paint --replay scoped2，按冻结归档核对两父提交，单独覆盖 c152385、f1dc351 的源码和测试。原安装桌面默认派发、停靠、激活与关闭回收 2/2，30.919/3.663s，exit 0。scoped2/summary.json SHA256 d1fff898e2fd1553f312ad78fc66b711450388aeba67da6ed57de3f9573eef69，默认用户状态校验未变。

### T-04 v12 候选身份复核及落地预检

- 复算 freeze-v12.py，SHA256 498d1ee9063100a48408adf8309700660831163e9899489d3aae901dc8242c54 与冻结时相同。候选 4 件、安装树 5750（含 staging 标记）、构建与安装记录 12、源码 tar 32。windows-audit.py 复核六仓提交对应的锁文件、29 个真实注册派发、原日志与收据哈希、123 个通过用例和两项独立补证、5 项 App 文件差量及 028/039 父身份与关闭重开。另读回 AutoEdit 正式 t 的 8 份收据（四个业务各 5/5，A2R 两拓扑各缺路径 1 和拒写恢复 2，均 exit 0 和正常回收），Todo R6 A/B 各 3150 文件，坏 B 拒绝且保持 A，4 个实窗检查均为 4→5 且 checked。汇总 26fe595eb2ca7cb6fb0fd3a6159d5bdf3077c703a948030aede62915e2046534。
- AutoOS 9b90145 仅按上项已核对差量固定 Chat、Launcher、Paint、Photos、Reader、Weather 六个 gitlink。Syslog 随 b3b489d。应用仓仅测试发生变化的保留原产品 pin。AutoCharts 仍为 008d8d5，落地时 main 805258f 另有直方图、组合图、地图，三文件冲突在独立合并分支 b306935 核销。第一次合并产生重复 hold_ms，随后旧 fs.file_size、常量和八处类型不匹配阻断。沿用同库大小查询、浮点常量函数与显式转换。4/5 后发现组合图导出读取成功对象的缺失 ok 字段报 500，改用 err_code 判定，删除 CSV 后重开再导出 1/1，新增直方图与离线 GeoJSON 逐值回读 1/1。chartsMerge9 原 v12 工具验证合并源 6/6，83.539s，exit 0，日志 be923284bc1282189b65575f2857004ded5b8ce0309dd614df02a1865cae80cf，四个变动文件与提交前逐个校验一致。此为合并验证，不替换发行包。
- 主线预检发现 AutoScape 和 AutoOS Config 两个旧 Cargo.lock 在本计划之前已有本地改动，分别 1、69 个文本冲突，保留待裁定。AutoMan 原 all-features 日志 exit 0，哈希输出是 PowerShell 格式化对象。新补验首次 --locked 发现 Reader 的工具依赖 wry 未带入 AutoMan 锁。auto-scape、auto-os、auto-lang、auto-web、auto-get 现有锁均通过 metadata --offline --locked。AutoGen 的仓内 -Zshare-generics=off 与 stable 不相容，进程级 CARGO_ENCODED_RUSTFLAGS=-Cdebuginfo=0 后原锁通过。

### T-04 交付清单与工作结论（r2，2026-12-12）

- AutoMan 4cac66c 仅锁定工具消费 wry 所需的七个额外包，未替换 v12。cargo build --locked --offline -p auto --bin auto 和追加 --all-features 的首次成功构建分别 211 和 18.08s。提交后只清理专属 target 内 auto 包，重建各 5.44/5.38s，--version 均为 auto 0.1.0+v0.6-pre-1277-legacy-retire-30-g4cac66c，exit 0。二进制 SHA256 949ae580c05d6b3fa6ee4564c55ee9ece3f1c1e594636ba1e7742a04d8ce6eb5、0fef48abfd2037089c864c44d3c5a44bc86f2c71af08a1fc9ebbf48e16714c9e。锁文件工作副本 SHA256 8806758f75073018266e8e1d3b8b83afea215f08e834fda4ad3ea87d8c881a60。
- 分母按 t01-scope 的 31 行及 13 个消费者逐项核销。A01 旧 pin/卡片用真实 A13 验收，A02–30 在 29 个注册项中逐一核对，Jade Edit 独立于 AutoEdit。A25 按原只读合同，A20 按 GL 实测并保留 D3D12 首次超时。v12 负控 V-NEG 与 B-A01 5/5。补证逐项如上，原失败与重放分列。AutoEdit、Todo R6 和发行安装/恢复在 V-03/V-04 收据中单独核验。
- CLI-SHELL 接 1336 T-02 实窗及 CLI、REPL、worker、HTTP；CLI-AI 真实工具 11 项。CLI-MAN 见上与 Core/Full 安装、生成读回；CLI-WEB 见独立 SDK 与六路真实 HTTP；CLI-DOWN、CLI-MUSK 分别复用 A03、A02 的实际 daemon 数据。CLI-GEN 见 t04-cli-gen-business-r2 的生成文件与反例，CLI-VSCODE 见正式 VSIX 与 LSP，CLI-CODER 及 CLI-CODE-RS 见隔离服务和提供者交互，不外推跨请求会话持久性。CLI-BOOK 保留 1028 对内 78 个活动与 950 个非活动格。CLI-AGE 按指定 M2 交付候选，ASSEMBLY 用真实 shell 根、注册、资源、Gallery 和生命周期。工作阶段 AC-01～04 已有对应结论，转 T-05 核验覆盖与合入身份，未代签 1336 联合门。
- 两份 12 月 5 日的旧锁已按用户专项许可分别 git stash push -- <单路径>，核对 stash 与原提交仅相差该路径，git show 恢复字节等同、其他状态未变。AutoOS Config 的 auto-os-config-back/Cargo.lock 123968 字节，stash 05b8138471ad8ce162eda3cd5834d495171d905e，SHA256 68c4da5129fa4624e6a151ae5fca98201a0ff8a2c378c8f42723e65f4ae51fa8。AutoScape 的 Cargo.lock 221490 字节，stash f367d632e69a673ed6a90fe6794b4b6bf72d0c12，SHA256 18806d409f2bee7f57530648e41873ed47d81de2788f895b98dddf5b1ab0d5e9。均为用户保留件，不随本计划清理。

### T-05 首轮独立复审退回（2026-12-12，needs_fix）

用户明确同意仅 PLAN-1324、1336 启动真实产品、打包、跨进程重开或实际编译的端到端验收从新增日常用例 10 秒门单列。保留原断言、原超时及耗时（相册冷启读回 77.568 s，直方图和地图 36.123 s），日常新增用例仍连同子进程按 10 秒审核。

复审在 AutoUI ae77a0c2 的 ace-bridge 集成测试 av_backend.rs 找到 6 个重复 Rust 定义。逐行比较 L261–538 和 L684–961 完全一致，移除前一块及分隔空行正好等于本地主线对应文件。仅退回该测试目标去重并复测，产品输入、T-04 已有凭证与 v12 包不变。待复核后再签 T-05。

### T-05 退回项修复与再提交（2026-12-12）

- 首轮针对 AutoUI 5d6ddebd（含 ae77a0c2）检查，f03ccbc7 去掉集成制造的 6 个重复函数。cargo nextest run --locked --offline --no-fail-fast --no-tests fail --test-threads=1 按场景、受检后端、缓存、挂载、快捷键、宿主命令、工具及 av_backend 集成筛选，首轮 24/25，7.650s，1889 未选。唯一失败是 12 示例中的 017-chat，解析器把 ~Stream<T> 规范成 Future<Stream<T>> 后丢掉了流标签过滤。AutoUI 7dcc46a3 仅在已分类为流的路由剥一层 Future，维持原 SSE 拒绝与非流端点，原 av_backend 13/13（5.321s）。产品 auto-chat 及 v12 原包未替换。对账原分支又恢复 cfb7c45f 的设置键序和终端隔离原测试，d3a4d21d 以 ace-bridge,mpv-widget 执行 av_backend 14/14（5.076s，新增项 0.176s）。
- AutoWeb 2fdcb7a 测试目标 E0428。ca1fd8a 保留同名测试的全体断言以及重生 HTTP 与 merged 共存的三条检查。首次指定了未创建的 AUTO_GENERATED_TARGET_ROOT 被拒，创建后 merged_receipts_preserve_only_fresh_http_reuse 和 scoped_api_generation_preserves_helpers_imports_and_resource_adapters 2/2，9.872s 和 5.012s，153 未选，主线净增 10 行测试。
- AutoMan 4cac66c bin/auto 与 plan005_av_ui_cli 的相对 URL 与受检 rs 选择 2/2（0.024/0.235s，40 未选）。AutoAI f1cac46 使用冻结 ash.exe SHA256 39ae400b9466214399c34212a7670ca626b8e367e9d9f9de5ecd9a25606c45e9，--exact live_av_bind_error_text_surfaces 实际 1/1，0.39s，无 SKIP。配置原生 42/42 共 0.12s 含新增 edit_field_text。Linux 专属宿主单测归 Linux 验证。
- 冻结复审增量。仅 7dcc46a3 改变混合 SSE API 的适配，已按影响复验 12 个示例的普通端点及原 AV 集成。其余仅为测试变更。保留 v12 原包与业务收据。

### T-05 第二轮复审，语法作用域核查（2026-12-12，needs_fix）

- 28 仓 204 个交付路径合并预演无冲突。windows-audit.py 复算与 26fe595e… 相同。冻结 dc6dedd2b2 执行 7 个固定职责组，ace-source 首轮 1362 通过、1 失败、1 跳过。失败为 p981_age_package_grammar_id_is_frozen，原 07ee56a6…，实际 572ce679…。其他固定组继续原样运行。
- 用同一 ace_syntax_grammar rlib 对主线 dbc29a4785 与候选 grammars/auto-source.at 逐个 compile_profile。普通 auto 和 auto-packages 增加 link 字段，age-component 编译结果完全相等。age-package 仅在两条 age-keyword-field-* 名称变为 keyword-field-* 后漂移。将候选这两个规则名复原再编译，完整 GrammarProgram 与主线相等（包括 identity），证实无额外 AGE 语法变化。限定修复仅在 981 测试中保留原值对照并冻结新名精确值，保留逗号正反例，不改生产代码、锁或 v12。

### T-05 退回修复、固定组实跑与定向复验（2026-12-12）

- 在 runtime 组 Lang dc6dedd2b2，首次缺预构建返回 PREPARATION_REQUIRED。cargo t ace-syntax ace-source ace-av ace-a2x --prepare-only 准备 1461.686 秒，按原目录发现规则登记同哈希 manifest。checkout_state 20da92a53c7903f0d71bd2d17b9e9006c9865ff34127dd1fdc0b1a3783eaadff。cargo t a2r-std auto-host-runtime auto-generation-core ace-syntax ace-source ace-av ace-a2x 原命令 2016.212 秒，退出 1。以下秒数为发现（含必要构建）/执行，未独立计时的清理含在整命令中。
- a2r-std 116/116（27.724/9.441），auto-host-runtime 143/143（16.823/2.942），auto-generation-core 58/58（33.962/2.229），ace-syntax 175/175（1.128/3.260），ace-source 1362/1363 加 1 ignore（0.615/14.539，见上次退回），ace-av 2087 通过、27 失败、384 未终结，执行 2114/2498，另 1 ignore（2.806/1800.028，退出 124），ace-a2x 675/675 加 15 排除（5.998/94.390）。未扩展 Linux/WSL 或正式性能档。
- 补齐 ace-abi 的 prepare-av-providers（56.91 秒）、ace-sqlite-provider（0.56 秒），以 parity1093_c 及原工具准备 C/Python/F0（25.415 秒）。复用同一预构建归档，原 fixed-tests.py 的 run_rust、verify_prepared 与执行锁，逐项比对 binary ID、test、独立终态与 child_validation。仅选失败或无终态 ID，维持原单测及组上限。供应库 23/23（8.790），原超时项 4/4（168.609），其他目标 236/236（6.347）。剩余 148 中 conformance 过滤选中 145，88 PASS 后到时退出 124（1801.034），57 未终结与另 3 项按名续跑。跨后端 17/17（1045.407），UI HTTP 27/27（3.932），传输 9/9（806.048），续传 7/7（469.107）。原组及 8 份补验结果的路径与文件摘要表 SHA-256 4e6505df35628230ee043251f951e800e1b0a68a33690286ca14b4136f95b5c9。按原清单取并集 2498/2498 具备真实通过终态，未把两次组时限退出改记为单次通过。
- 5777161d19 只增加 981 同一测试的两条规则名反向编译及精确值对照。rustfmt --edition 2024 --check 和 git diff --check 通过。cargo t ace-source --prepare-only 90.968 秒，cargo t --run-prepared 指向 prep2/prepared.json，整命令 21.764 秒退出 0，发现 1.918 秒，执行 19.802 秒，1363/1363、原 ignore 1，child_validation 有效。原失败用例 0.396667 秒通过，保留原逗号正反例。其余组、安装物和业务判据未变。
- 用户允许仅对 1324 和 1336 的真实端到端验收单列。保留相册 77.568 秒、图表 36.123 秒等真实启动及重开时间与原超时。新日常测试仍受 10 秒限额。暂存增量缓存的递归删除曾被自动审批拒绝，1320 个 bin 文件改用 NTFS 压缩，SHA-256 未变。23 个既有目录联接首次摘除被拒后，用户限定授权仅摘联接，逐项验明路径和目标，非递归摘除 23/23，现存目标保持，原先缺失的 windows-toolchain-target 仍缺失。六个原含联接目录重新跑 wt-guard 均 clean。stage: work，outcome: pass，next: review。

### 2026-12-12 · 交付后路径与持有核对

- 归档 774b20ef4d 后清理。A29 的 sc12-r3 早期验收留有 downloads-service.exe（PID 36920）。以 receipt.service 校验路径和 SHA-256，父进程已退出，仅监听回环 17854 且无活动连接，停止后等待退出。未把该次服务回收算成测试自动完成。
- C:/Users/zhaop/.codex/worktrees/ 下 lang-1324 与 lang-1324-runtime 共 25 处工作树。23 个联接仅摘联接，逐项复核目标后再按用户授权清理计划专属缓存。所有移除前的 wt-guard 均 clean。中断时 runtime/auto-lang 的 .git 文件已移除，重扫 clean，git worktree prune --dry-run 仅列该项，核分支已合并与登记路径一致后清除失效登记。28 仓复核无 1324 工作树。已合入分支按 git branch -d 回收。早期冲突移植的 Lang codex/plan-1324-dev（83aa3e9c）与 UI codex/plan-1324-ui-route（eca6226a）保留原引用。自动审批以 blocked by policy 拒绝引用迁移及清空组目录的组合命令，未强制删除两条分支，两个组目录均为空。
- 逐项核对 1324 专属输出、活动进程及链接。D:/autostack/plan-artifacts/plan-1324 删除 872 个条目，共 910236 文件、122975030938 字节。两个工作树组的其余输出 30 个条目，共 272053 文件、43407421581 字节。各删除路径均已核不存在。两清单 SHA-256 分别为 acb626369212b6c962789eea3eb45e42adf479237b31278817943dad4dcfe377 与 415785a56825f140d1ea466e10a4e48583829ad21511b6f447e6f2963e064835。清理后逐项核 v12 原件的文件名、字节数与内容哈希，候选 4、安装 5750、记录 12、归档 32 全部一致。
- 由 1324/1336 保留 freeze-v12.json 所列原件，原包与哈希待用户解除冻结。windows-audit.json 和 v12-settings-source/auto-os/apps/auto-os-config 供 1336 收据核对与四仓设置实测，在联合验收完毕后释放。后者 11766 文件、3800467615 字节，按 scope 相对路径、制表符、文件 SHA-256、换行逐条叠加摘要 541efbd2a82935144b0da2ab95b242033e1bbf8923e91d86c53e2effcbbf14ae。
- 早期默认 desktop-storage.json 曾发生变化，原记录 28DB8151…，本次只读复核 C4DB2FDB2C0897211468878BEFFE3078D5E253FC00A8BA2FB10841406137BE39，和隔离复测后相同。两份 desktop-user-state-* 摘要与 t04-cli-code-rs/reclaimed-default-settings.json（FBF3FF25E57C5EF50958D331C506D4DCF77836B1814FEF56661E031977E84E6F）、初期 AutoUI 的 23 字节 .am/state.at 移出后保存在 legacy-ui-state.at（904FED77E2E233290784516BE57CCCEF3A4DCE08FB6F63F3E12D236353488C6C），由用户持有至确认释放。原仓两份 Cargo.lock stash 仍在。既有共享 provider 和 AutoMan 配置未删。
- 自动审批以 blocked by policy 拒绝删除 review1324。Plan 1324 持有该目录 5957 文件、1365354218 字节，解除条件为获得可执行的清理授权、复核无活动进程及无链接后回收。此前被拒的联接与增量缓存已在明确授权后处置。禁止将剩余目录算作已删除。

## 10. 待澄清事项

原 os-config 注册差额已按 AC-02 验收。1323 已归档，AutoEdit 正式发行入口、编辑保存与失败恢复已验。Windows 无待澄清项。联合候选另按 1336 执行。
