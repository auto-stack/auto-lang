---
plan_id: PLAN-1324
status: executing              # drafting → executing → execution_done → reviewed → archived
feature_name: m2-windows-app-acceptance
author: []
created_at: 2026-12-10
updated_at: 2026-12-10
plan_revision: 1

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: []
touched_goals: []             # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: []                   # 受影响的 specs 路径，如 [auto-lang/vm]
current_step: 0
total_steps: 6
---

# [PLAN-1324] Windows M2 应用逐项补验与 os-config 后端收口

## 0. 变更摘要

2026-12-10 r1。承接 PLAN-1320 物理删码后的 Windows 产品验收差额，落实 AutoUI PLAN-172 的 `os-config` 交接，并将 AutoEdit 和 013 AddTodo 的专项收据纳入同一 Windows 候选。当前开展 T-01 候选与验收矩阵冻结。

## 1. 目标

以删除旧链后的同一组 Windows 候选，逐一验收原支持的生产入口、安装载荷和 App 业务，交出 `V06-ACE-04` 的 Windows 产品补验清单。在正式安装包内修复并验收 os-config 真实后端，并按原合同关闭 `D-1015-UI-ADD`。AutoEdit 的 ACE/A2R 宿主实现由 PLAN-1323 负责，本计划消费其合入版本做产品复验。

## 2. 架构方案

复用正式 ACE AV/A2R/A2TS、AutoUI/AGE 及产品已有的原生宿主和部署拓扑。配置中心从 `auto/pac.at` 跟随当前 `back` 声明与发行配置，验证 `auto/src/front` → 正式 ACE host call 或已批准的原生桥 → 应用后端 → 实际配置。失配和错误按原契约返回，旧执行或生成链不可作为回退。

## 3. 技术栈

Windows 正式 AutoMan SDK/安装包，ACE AV/A2R/A2TS，AutoUI/AGE，OS 桌面及 RQ 宿主，Auto 源与 Cargo 生成/原生后端。执行时从固定提交的仓内 runner、manifest 和安装说明提取命令与断言。

## 4. 需求分析与背景调查

- [全局总览](../specs/overview.md)、[Design 55 §16.4a](../design/55-ace-m2-complete-language-and-product-replacement.md#windows-m2-retirement-followup)、[v0.6-M2 关口](../roadmap-v0.6.md#v06-m2-tag-gate)与 [OS-064 §5–7](../../../auto-os/docs/plans/archive/064-ace-desktop-and-app-migration-batches.md#单app批次) 确定继承范围。`V06-ACE-04` 仍按 PLAN-959/1274/1275 的实际入口分母对账。[1274](archive/1274-windows-ace-cli-legacy-retirement.md) · [1275](archive/1275-windows-ace-ui-vue-retirement.md)
- PLAN-1320 验过语言和下游构建、AutoShell 包以及 Man/Web 安装。AutoUI 159 的历史 App 截图为 27/29，172 为 40/40 demo 且 os-config 报 404。172 记载转交 AutoOS 173，本次在 AutoOS 活跃计划、归档和工作树均未找到对应合同，实际交接记在本计划 T-02。AutoUI 155 的复审按原计划进行，可复用同身份、同断言的证据。[1320](archive/1320-autoui-ace-frontend-and-core-deletion.md#验证记录) · [AutoUI 159](../../../auto-ui/docs/plans/archived/159-av-full-matrix-reverification-and-diff.md) · [AutoUI 172](../../../auto-ui/docs/plans/archived/172-av-backend-and-40-demos-closure.md#2-验收结果)
- AutoEdit 在 1322 的真实 merged A2R 启动到 `auto.widget.editor.set-text.v1` 准入失败。1323 已合入，完成编辑器宿主、A2PY 目录回归和 AutoEdit merged 原生窗口复验。`auto-edit` 与 OS-064 A10 `jade-edit` 有独立源仓和 manifest，分别出收据。[1323](archive/1323-a2r-editor-host-and-a2py-catalog.md) · [AutoEdit A2R 路线](../../../auto-edit/docs/designs/005-ace-a2r-rs-route.md)
- 本次授权涵盖路线图与计划登记。1321/1322/1323 由各自工作树交付，1324 使用独立同组工作树。1324 预期触面为 `auto-os-config`、产品归口 `auto-os`、`auto-ui` 及相应 App 源 owner。共享编译器或宿主的新缺口由所属计划交付后复验，避免与在途计划同时写同一触面。
- 2026-12-10 用户授权按本路线实施。候选准备对账 AutoOS `1cd91db` 的 `apps.manifest`，Git blob `b5ee6907537a12e79d81e3c94835ac411cc7db71`，共 29 个 active（28 ACE、1 native）。AutoOS PLAN-095 已补其中 28 个 ACE 入口的 A2R 首帧审计，6 通过，22 诊断（后端 7、A2R 降阶 7、生成 Rust 编译 5、源准入 3）。T-01 将这些诊断逐项映射到实际默认入口与原支持格，复用同身份、同断言的数据，并登记 native AutoScape 与独立 AutoEdit 的实际业务验证。统一指定 A2R 的首帧结果记录在该模式下，适用性由原产品合同和发行 manifest 决定。正式候选需再次固定发布 pins、运行命令和完整业务 oracle。[OS-095](../../../auto-os/docs/plans/095-ace-candidate-a2r-audit.md)

## 5. 详细设计

### 候选、应用分母与逐项收据

从 OS-064 **A01–A30**、959/1274/1275 受支持消费者和实际发行 manifest 建出唯一的逐格清单。每行按 App/消费者 ID、入口、支持模式和部署拓扑标识。对账 AutoUI 159 的 29 个截图项，另登记 `auto-edit` 与产品 manifest 发现的支持入口，记录映射、去重或原合同明确的非适用理由。OS-064 收口时登记 29 个 active App，A01 独立 Kanban 已退役，迁移验证按 A13 的真实 AutoTodo 入口执行。`jade-edit`、`auto-edit` 独立成行，共享宿主与 Gallery 容器按 OS-064 ASSEMBLY 单列。AutoShell 的 CLI、默认会话、worker、HTTP server 和 GUI/AutoAI 真实调用按 1274 原合同单列。保持 987 已裁定的延期范围。[OS-092](../../../auto-os/docs/plans/archive/092-autotodo-assembly-and-kanban-retirement.md#7-验收标准)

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

### os-config 专项

T-02 先用 `auto/pac.at`、`auto/src/front/modules_store.at`、`auto/src/back/api.at`、`auto-os-config-back/api.at` 和实际 dispatch 日志重建后端来源表。把已声明、实际调用、已注册、发行装入逐个对账。AutoUI 172 的 17/54 与 `modulesCount` 404 是复现起点，实际分母以该候选为准。按产品既有 API 语义补齐正式 ACE/原生派发、真正缺失的注册和装包。用含多模块、多分组的已知配置验证准确计数和分组映射，再走实际 UI 读写。另用坏配置和缺后端验证受控失败与错误诊断。

前置静态核对 `auto-os-config@2e1b8cd`。模块侧栏的 `modules_store.at` 从 `back.api` 导入 11 个符号，外置契约均声明。`auto-os-config-back/src/lib.rs` 的 17 个注册只覆盖其中的 `fetchModulesRaw`，`modulesCount`、`moduleAt`、`groupCount`、`groupAt`、`groupMemberCount`、`groupMemberAt`、`standaloneCount`、`standaloneAt`、`groupOfModule`、`getHash` 共十项依赖其他派发路径。先查实当前候选的可用路径和实际调用，再决定注册与源码归口。此记录是源码对账，T-02 的正式装包和实际业务仍待验证。

OS-095 首帧审计在 `auto-os@f7d226d`、`auto-os-config@2e1b8cd` 的 merged 后端出现更早的阻断。`auto/src/back/api.at:449` 的 `selectOptionsOf(spec any, ...)` 被当前 ACE 前门作 `source.syntax` 拒绝，原诊断为 `expected parameter name, found spec`。T-02 先在支持的 ACE 后端路径清洁生成、验证源契约和参数类型，越过语法首错后继续核对上述十项派发和实际业务。

### 规范增量

本计划沿用 OS-064/1275 的支持范围、业务和安全合同。修复恢复既有能力。若证实必须变更公开合同，由所属仓先记录实际旧/新行为、适用入口和验收，独立复核后同步对应 Spec。

## 6. 测试设计

| 用例 | 入口与判据 | 对应 |
|---|---|---|
| V-01 | 清空生成缓存，用正式安装入口在隔离目录启动每行的支持模式。检查源码、锁、发布产物和执行身份，实际业务及关闭符合上表。显式旧引擎请求受控拒绝；缺新工具或错包身份与旧链拒绝可区分。 | AC-01、AC-04 |
| V-02 | os-config 的模块列表经真实 UI 和后端派发。固定非空模块集的侧栏、分组、计数一致。写主题/策略后重开读回，坏配置/非法值和后端缺失产生受控失败。 | AC-02 |
| V-03 | AutoEdit 实际工具/包完成编辑与读回，覆盖宿主派发和权限负控。013 使用实际生成的 A、B 和恢复 A 包验证独立输入、列表增量和勾选。 | AC-03 |
| V-04 | 在发布候选中复核确认过的所有行、适用 `default`/`all-features` 构建、真实安装/重装和历史版本恢复。确认旧路径恢复仅使用隔离的旧版本产物。独立使用原入口重放缺证、修复与身份变化的格。 | AC-04、AC-05 |

上述用例尚未执行。实际命令与选定固定组按 T-01/T-04 的触面登记，ACE 共享路径变更明确补 `cargo t ace-a2x` 或其实际涉及的组和真实消费者验证。主检出单实例 `cargo t all` 归 M2 批量回归关口，本计划提交可复用的 Windows 候选身份。

## 7. 验收标准

- **AC-01（work）**：OS-064 A01–A30、额外产品和原支持消费者均有入口与业务结果，逐格记录 PASS、原合同适用性或阻断，`jade-edit` 和 `auto-edit` 独立核销。
- **AC-02（work）**：os-config 实际装包及正式派发满足 V-02，修复后的注册、产物和 UI 读写收据同源；原合同要求的每种后端部署形态过关。
- **AC-03（work）**：1323 交付后的 AutoEdit 产品验证和 013 AddTodo 的 A→B→恢复 A 全部通过。013 债务台账记录关闭依据。
- **AC-04（work/review）**：Windows 正式安装候选满足 V-01/V-04，旧链构建依赖、装包、初始化及调用控制结果满足原 1274/1275 合同。全部适用产品格有证据、无未解红项。
- **AC-05（review/merge）**：独立复核逐格覆盖及候选源/锁/产物身份，核实实际业务断言和负控，向联合签收交可复验的 Windows 清单。

## 8. 执行步骤

- [ ] **T-01（work）** 按 OS-064 §5–7、959/1274/1275 及发行 manifest 冻结分母、命令和 oracle，锁定删码后基面与 Windows 产品 owner。验 AC-01。
- [ ] **T-02（work，依赖 T-01）** 由 `auto-os-config` 实现并自验正式后端迁移、API 注册和包来源，`auto-os` 验桌面装配。按 V-02 关闭 AC-02；需要通用桥修复时交 `auto-ui` 的相应触面 owner。
- [ ] **T-03（work，依赖 T-01，AutoEdit 正式复验依赖 1321→1322→1323 落主）** 由 AutoUI 源/生成器 owner 解决 013 的实际绑定差额，App owner 执行三阶段 AddTodo。由 AutoEdit owner 消费 1323 落地候选，按 V-03 验完整业务。验 AC-03。
- [ ] **T-04（work，依赖 T-02/T-03）** 清洁构建和安装采用同一候选的 Windows 发布与应用包，从真实桌面或 CLI 入口逐格执行 V-01/V-04，登记失败归口并复验。验 AC-01/04。
- [ ] **T-05（review，依赖 T-04）** 独立核应用分母、所有已知缺口的真实 dispatch、逐格业务 oracle 和安装后负控，绑定计划 revision 和实际候选。验 AC-04/05。
- [ ] **T-06（merge，依赖 T-05）** 核落主身份和变化触面，交 Windows 收据、关闭相关债务、更新路线图并归档。联合签收按路线图汇合 Linux 和批量回归收据。验 AC-05。

AutoLang 使用 `C:/Users/zhaop/.codex/worktrees/lang-1324/auto-lang`，分支 `codex/plan-1324-dev`，触及外仓时使用同组兄弟工作树。计划材料统一登记在 `D:/autostack/plan-artifacts/plan-1324`。

## 9. 复审记录

2026-12-10 · `stage: new`，`PLAN-1324`，`plan_revision: 1`，`outcome: pass`。依据用户本轮路线图与逐 App 验收要求及本计划 §4 的冻结收据。`next: work`，按 §8 前置开始，当前无实现或运行收据。

2026-12-10 · `stage: work` · `PLAN-1324 r1` · 开工。用户授权按 1324 → 029 的顺序执行，由当前 Codex 会话持有 1324。专用工作树位于 `C:/Users/zhaop/.codex/worktrees/lang-1324/auto-lang`，分支 `codex/plan-1324-dev`，起始提交 `ac9cb2e0326dc0a33086d375ef73b8e1de7567df`。冻结业务矩阵、候选及公开入口后做 T-02 与 T-03。AutoOS PLAN-096 负责 os-config 源码和后端统一供料，1324 负责实际安装成果及 Windows 产品验收。T-01 的计划进度在完成核对后记录。

## 10. 待澄清事项

- os-config 发行形态的 API 注册差额由 T-02 核定。关闭条件为真实候选的 API 集合与产品合同一致、AC-02 通过。
- 1323 已完成正式复审、两仓落主及归档。1324 使用其交付能力验证实际发行入口、编辑保存与失败恢复。
