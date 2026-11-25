---
plan_id: PLAN-1128
status: execution_done
feature_name: AutoScape 原生 Gallery 首批整合
author: [Codex]
created_at: 2026-11-23
updated_at: 2026-11-25
plan_revision: 1
current_step: 6
total_steps: 8
depends_on: [PLAN-1109, PLAN-1111, PLAN-1112, PLAN-1118, PLAN-1119]
supersedes_spec_components: []
new_spec_components: [docs/specs/ase/native-gallery-integration.md]
touched_goals: [GOAL-010]
affects: [ase, age/autoui-runtime]
---

# [PLAN-1128] AutoScape 原生 Gallery 首批整合

## 0. 变更摘要

2026-11-23 用户确认用现有 ACE/AGE 把 1112 已交的原 Gallery 013 Todo 接入七区 AutoScape。首批目录收 Counter、Clock、Todo，验按需装载、数据重启保存、至少一份真实教程和源码预览与运行版本一致。同步 [ASE 路线](../design/strategy/ase-m0-delivery-roadmap.md)。当前 0/8，起草而已。

## 1. 目标

- Windows x64 的 `autoscape_window` 同一七区原生窗口中，Gallery 卡片、地址栏、收藏和历史均经同一导航入口打开 `app://auto.demo.todo/`，出现原 013 业务视图和真实可操作控件。既有 Counter、Clock、HTTPS 只读文档和宿主诊断入口保持原行为。
- Gallery 首页、浏览目录和预览教程/源码不创建 guest，不装配/编译 Todo 运行闭包，也不取得 Todo 租约或激活服务。显式导航才准备包，首个合法业务请求才激活同一 Realm 的服务。关页、切换、撤销和最后 owner 回收按已交边界验收。
- 持久化沿 1112 的显式数据根和原子快照。在真实浏览器进程重开后，通过收藏读回相同根的最后成功提交。保存仅在用户授予的数据根内发生。
- 以现有目录元数据和实际选中的示例闭包为依据，将 Todo 的真实教程、只读源码及运行证明绑定同一来源修订。首批范围为这三个本地入口；AutoOS 默认 Gallery 切换、全目录移植、跨进程共享写、远程应用/服务、AGE 混合样例分别按后续计划。

## 2. 架构方案

`Gallery 元数据/地址/收藏 → 1118 导航代次和装载票据 → 1112 受检 Todo 包会话 → 1111 同进程绑定及 Realm → AGE/AutoUI 原生视口`。Counter、Clock 继续走单 Node 车道。ASE 控制已登记目标、首次装载、来源身份与提交；ACE AV 负责受检业务和 typed 服务；AGE/AutoUI 复用既有包视图与输入适配。教程与源码预览各在用户显式请求时读，使用原生 AutoDown 与只读源码视图，不启动 Todo 会话。

## 3. 技术栈

AutoUI 主写面为 `crates/auto-ui-runtime/src/ui/{ase_browser_shell,ase_m0_sessions}.rs` 和 `examples/autoscape_window.rs`。沿原 owner 的 `NodeDesktopBridge::load_package`、1112 原生包渲染/输入接缝和 AutoDown 的 `autodown_render.rs`。语言仓承载计划、ASE 目录/来源身份适配（需要时）及规范；`experimental/ase-m0/src/todo_service.rs` 为已交服务，不再写一套。拟工作树 `D:/autostack/.wt/lang-1128/{auto-lang,auto-ui}`，分支 `plan-1128-dev`。auto-os 产品目录只读对照，按需补 auto-down/auto-web detached 依赖。材料统一登记到 `D:/autostack/plan-artifacts/plan-1128/`。

## 4. 需求分析与背景调查

本次授权限本计划和路线文档，未启动实施、工作树或构建测试。核对基线 auto-lang `8a52d7364`、auto-ui `40abfb1f`、auto-os `cdb4883`。工作阶段重新锁定各正式提交、工具版本、Schema/ABI/profile、源文件清单及已有测试入口。依据 [Gallery 设计和验收](../design/strategy/autoscape-native-gallery.md) 和 [模块总览](../specs/overview.md)。

| 实际接缝 | 现状与本计划职责 |
|---|---|
| [本地七区外壳](../specs/ase/local-browser-shell.md)、[HTTPS 只读规范](../specs/ase/autoweb-https-readonly.md) | `AutoscapeHost` 已有统一地址、历史、收藏、撤销。当前外壳冻结 Node/目录/网络文档，Node 视口只投影文字、状态、按钮。Todo 需要接既有包视图及其真实文本/载荷输入。 |
| [1112 原生 Todo](../specs/ase/native-todo-persistence.md)、[1111 本地绑定](../specs/ase/local-service-binding.md) | 真实 Store、包 UI、typed 回传、共享 Realm 和独立持久根均已验。当前 `AseSessionHost::with_todo_project` 在登记时读前端源并收集包单元；七区入口须延后此准备工作，沿 `begin_open/mount_open` 的导航代次和容量接同一业务。 |
| [原教程](../../../auto-ui/examples/ui/013-todo/README.md)、[原包清单](../../../auto-ui/examples/ui/013-todo/pac.at)、[现行 Gallery 登记](../../../auto-os/ui-gallery/src/demos-registry.ts) | 真实示例由 AutoUI 013 项目持有；现行登记用于目录与对照。README 有旧的 Vue 说明和源码示例，T-01 按 1112 实际闭包核对并标明适用入口，必要时只更新所用原教程段落。源码预览直接取实际受检输入的作者源。 |
| [AGE 1099](1099-age-av-mixed-showcase.md)、[1075 AV 会话规范](../specs/ace-migration/m2-age.md) | 1099 可并行推进独立混合场景验收。1128 的固定样本均能消费现有 ACE/AGE，硬依赖表不含 1099。未来混合样例需要 1099 的正式原场景组合、呈现、输入、生命周期接口。 |

## 5. 详细设计

- **T-01 先证一条真实接线。** 在已交的七区窗口，以原 013 源在标准导航动作后进入实际包视图，验证一次业务文本输入及新增传过受检 Store、1111 服务、完成回传和原生帧。用 `ase_m0_sessions_window` 的 1112 交付作为参考，记录共同视口、取证点、准备时机、所有者和变更最小面。若共用包视口签名有缺口，沿 AutoUI 现有渲染/输入 seam 最小接入；引擎通用缺口交其 owner。
- **目录和按需装载。** `app://auto.gallery/` 用轻量登记元数据和索引显示三条样例，提供标题/分类或关键词筛选、预览和打开。身份、显示名、可信项目根、修订和可预览文件来自同一描述，导航三个入口均解析到 `app://auto.demo.todo/`。目录、搜索和预览阶段不读取 Todo 运行闭包作装配准备；用户显式请求预览时只读所需文档或源码与核验所需身份。首次 Todo 导航才读取、装配和编译所需闭包；首次合法服务请求才启动或复用服务。检测已读字节、包准备、ACE 编译/链接/初始化、会话、租约、worker 和监听，避免仅依赖无 worker 的结论。保持既有两活 guest 上限，容量不足保留已提交页；切回仍驻留的实例复用其状态和服务。
- **原生 Todo 与持久化。** 同一导航使用 1112 已交 Store/视图和输入处理，保存操作经过真实 typed 服务。可显式供给 1112 已有绝对数据根；未授予时走内存模式。浏览器收藏配置与 Todo 数据根分开。两个同 Realm 页签共享已提交的列表而各自保留草稿。切换、刷新和重开按既有合同保留耐久数据；撤销阶段不向新页签投递旧完成，不盲目重试可能已经提交的写入。关最后一页及退出浏览器核 lease、workers、挂载和 ACE 状态根回收。
- **教程、源码与已运行版本。** 固定 Todo 条目的发布版本、源修订及实际前后端包闭包身份，并登记教程和可预览源码的受信相对路径与内容摘要。教程正文至少覆盖一项本次实际验收操作。源码以只读文本展示原 `src/front/app.at`，并至少可查看一份实际运行的 Store 或后端源码。UI 同时显示项目版本和来源修订；证据绑定读出的文档和源码字节、实际 AV 前端输入和 1111 后端包摘要，避免仅以同名 `1.0.0` 判断。前台编译及后端懒激活需使用同一已校验来源，T-01 确认复用现有不可变来源/包准备的最小做法，保留原 runtime 的 Schema、ABI 与缓存判定。
- **版本变化和排程。** 版本/摘要不符、越界或缺失文件具名提示。旧会话与其已校验预览可以继续配对；不可取得匹配内容时提示预览不可用，由用户重开验证新版本。取消或晚完成不能把另一版的正文提交到当前目标。1099 使用独立树并行，涉及共享文件时由原 owner 先交接口。混合样例另立接入范围，等正式交付后验其图形组合、输入与关页回收。

### 规范增量

| ID | 操作与目标 | 验收依据 |
|---|---|---|
| SD-01 | 新增 `docs/specs/ase/native-gallery-integration.md`，记录三项登记、七区打开、懒激活、数据授予与版本配对 | AC-01–04。范围按真实窗口、加载审计及拒绝证据落地。 |
| SD-02 | AutoUI owner 在 `docs/specs/runtime/ase-m0-frame-consumption.md` 添加实际包视图、输入与七区消费入口；ASE 路线/设计登记首批达成范围 | AC-01/02/06。落地版本与 1112 独立入口并存。 |

## 6. 测试设计

以下均待执行。测试用隔离的真实原 013 闭包、独立浏览器配置及数据根。业务断言来自受检 Store、typed 回传、帧与磁盘字节；证据按工作负载登记可比项，无需推断总提速。

| ID | 执行入口与判别结果 |
|---|---|
| V-01 | T-01 最长链先证，T-03/T-05 用 `autoscape_window` 及拟增 `--test autoscape_native_gallery`。逐一使用 Gallery 卡片、地址栏、收藏打开 Todo，通过同一地址、会话与原生控件验证实际输入→新增、切换完成、编辑、筛选及回读。含后退/前进、Counter 输入及 Clock 切回校时。 |
| V-02 | 实际目录启动、搜索、教程/源码预览与首次打开分阶段计数。前几阶段零 Todo 包准备/编译、guest/租约/服务初始化、零 demo listener/子进程；预览仅允许其局部资料读取。首次打开才发生包准备，首个合法请求才激活后端，同 Realm 双首次只一次初始化。切回仍驻留项不重复准备；关闭最终回到无 owner。 |
| V-03 | 真窗两个会话在同一显式数据根添加含 Unicode 的条目、编辑和完成，看另一个页签的已提交列表与独立草稿。关闭一页、关闭最后页、退出进程后从收藏重开，核真实 `todo.json` 的行及 next_id 与界面相符。对照默认内存重开、未经授予的路径与写入错误，以及取消迟到和容量拒绝；原数据与合法旧提交保持可读。 |
| V-04 | 同一 Gallery 条目打开真实教程和只读源码，记录显示版本和文件摘要，对比实际 AV 前端闭包输入与后台绑定摘要。使用形状合法但错修订的教程或增量修改的源码/闭包作为反例，陈旧预览和不匹配装载不可被标为当前版本；已打开旧会话仍关联原有身份。验证目录到业务和预览切换互不触发隐式装载。 |
| V-05 | 以现有启动入口排单真窗档，记录目录可操作、首次 Todo 交互、切回、关闭资源和计量采样，保留自动与真人/物理输入的实际覆盖。运行 AutoUI `cargo test -p auto-ui-runtime --features ace-bridge --test <目标> -- --test-threads=1`，覆盖新增目标、`ase_native_todo`、`autoscape_shell_navigation`、`autoscape_autoweb_readonly` 及实际影响的 Clock/会话目标。语言侧试验 workspace 有改动则跑 `cargo t ase-m0`；若确触及 ACE 生产者补受影响固定组。Windows 不运行 Linux/WSL 腿。 |

## 7. 验收标准

| ID | owner_stage 与验收 |
|---|---|
| AC-01 | work。七区外壳真实运行原 013，三个打开入口共享身份和导航，包视图、实际输入、受检回传与 Counter/Clock 切换均可复跑。V-01/05。 |
| AC-02 | work。目录、搜索与预览阶段无应用装配/编译、服务或 guest；显式打开分阶段激活，同 Realm 共享且后退/关闭/晚完成资源与状态正确，真实计量可对账。V-02/03/05。 |
| AC-03 | work。显式数据根中至少两个独立浏览器进程验证重启恢复。内存/持久模式、草稿、租约和失败边界保持 1112 合同。V-03。 |
| AC-04 | work。教程、只读源码和实际运行输入可按版本及摘要追溯，故意不匹配能被识别。完成 ASG-11 的首批 Todo 子项并记录 ASG-01/04/05/06/10 适用证据。V-04/05。 |
| AC-05 | review。独立复审 AC-01–04、真实受检链、按需触发、资源终态、版本检查负控、已有行为及新增告警。 |
| AC-06 | merge。冻结职责及消费者复验，落地 SD-01/02、归档和清理，对外声明以已验范围为准。 |

## 8. 执行步骤

有原生任务工具时，开始实施前按以下 ID 登记任务。

- [x] T-01 核定七区窗口到真实 Todo 的接口
  - owner_stage: work。核 `AutoscapeHost`、`AseSessionHost`、1112 原生视图消费与真实样例来源，跑 V-01 最短链，冻结版本和数据授予。AC-01/04。
  - [✅] 七区内容视口改接共享包视图 `selected_package_view()` + `ShellMsg::Package(NodeDesktopMsg)`（真实标签/事件/文本输入入 980 typed 队列；文字投影仅回退）；Todo 身份 `auto.demo.todo` ↔ 会话 key `todo` 单点映射。会话层 `with_todo_project` 降为轻量登记，首次导航才读闭包/建服务。V-01 最短链：CPU `p1128_v01…`（7.48 s，SetInput+AddTodo→受检 Store→帧回读含 Unicode 行）；真窗 B3（228 帧）完成同链。数据授予 `--todo-data` 显式根（None=内存），与收藏配置根分开。
- [x] T-02 接三项目录和按需装载
  - owner_stage: work；依赖 T-01。扩展现有登记、搜索和统一导航，把前端闭包准备延至 Todo 导航，保证目录和只读预览的零激活计量。V-02，AC-02。
  - [✅] 新增 `ase_gallery.rs`：三项登记（Counter/Clock/Todo，标题/分类/关键词/版本/来源修订/教程/源码摘要）+ 关键词筛选 + 预览读取与摘要核验；`app://auto.gallery/` 索引零 guest。零装载证据：CPU `p1128_v02`（0.02 s，loads 0 / prepared false / reads 0）；真窗 A 档 37 帧（loads 0、prepared false、3 次预览核验 12,145 字节）。首次 Todo 导航才准备 7 文件 25,844 字节并编译（loads 1）；切回仍驻留会话零额外装载。两活容量上限沿用。
- [x] T-03 接原生包视图和 Realm 持久化
  - owner_stage: work；依赖 T-02。接 1112 真实视图、输入、会话和本地回传，复用显式数据根，核关页代次/重新打开。V-01/03，AC-01–03。
  - [✅] 包视图真实输入/按钮与 1112 本地回传同队列（真窗 B 330 帧、2 次装载、4 次受检派发、1 次耐久写，可见帧含新增行与 `4 items left`）。显式数据根跨宿主重开：CPU `p1128_v01…` 与真窗 B3→C3（新进程经收藏重开读回 `PLAN-1128 关窗 ✓` 并追加 `关窗重启保留`；`todo.json` rows id0–5、next_id 6）。关窗终态 leases/workers/owners=0、cleanup_error null。双页签/同 Realm 共享与末次租约回收由 `ase_native_todo` 复跑（1/1，9.53 s）。
- [x] T-04 接真实教程、只读源码与版本核验
  - owner_stage: work；依赖 T-02。绑定来源修订、文档与源码摘要、实际前后端包身份，完成版本变化和拒绝负控。V-04，AC-04。
  - [✅] 冻结 Todo 来源修订 `482f0c2c…`（7 文件算法）、教程与 4 份源码摘要；预览只读一份文件并核摘要、显示 version+revision（真窗详见 preview_log：教程/Store/后端源码均 verified）。负控：`p1128_v02` 篡改教程/缺失文件/越界索引具名拒（0.02 s 内含目录档），`p1128_v04` 闭包增量→`source revision mismatch` 拒载、零会话（0.87 s）。登记摘要与真实树一致由 `ase_gallery` 单元锚（`todo_frozen_identity_matches_the_example_tree`）钉住。
- [x] T-05 完成原生真窗与受影响组验证
  - owner_stage: work；依赖 T-03/04。跑 V-01–05，记录进程重开、启动/关闭计量、已有行为和未覆盖档。AC-01–04。
  - [✅] 新增目标 `autoscape_native_gallery` 3/3（合计 9.49 s；单案 0.02/0.87/7.48 s ≤10 s）。受影响组复跑全绿：`ase_native_todo` 1/1（9.53 s）、`autoscape_shell_navigation` 21/21（1.99 s）、`ase_m0_sessions` 9/9（2.50 s）、`ase_clock_lifecycle` 5/5（2.24 s）、`autoscape_autoweb_readonly` 13/13（25.44 s，均 `--test-threads=1`）；同轮 rustfmt 通过。真窗档：A 37 帧零准备；B 330 帧/2 装载/`package_view=true`；C 225 帧收藏重开读回；B3/C3 收口关闭终态归零。真窗采样一次：0 子进程、0 TCP、WorkingSet 234.8 MB。语言侧无源码改动，`cargo t ase-m0` 按条件不触发（记录）；Linux/WSL 腿按仓规排除。
- [x] T-06 冻结证据与规范候选
  - owner_stage: work；依赖 T-05。对账运行入口、冻结修订、验收状态和 SD-01/02，记录 Gallery 与混合样例后继的消费接口。AC-01–04。
  - [✅] SD-01：新增 `docs/specs/ase/native-gallery-integration.md`（三项登记/懒准备计量/包视图输入/显式根重启/修订核验/ASG 映射/边界）。SD-02：AutoUI `docs/specs/runtime/ase-m0-frame-consumption.md` 追加首批消费节；ASE 路线与 Gallery 设计登记首批达成范围（work 6/8，待复审）。原始证据在 `D:/autostack/plan-artifacts/plan-1128/`（真窗 A/B/C、B3/C3、采样与脚本），merge 时折入本文件并删除。
- [ ] T-07 独立复审
  - owner_stage: review；依赖 T-06。核生产入口、受检业务、版本负控和关闭终态，复验关键样例。AC-05。
- [ ] T-08 正式落地
  - owner_stage: merge；依赖 T-07 pass。复核冻结职责并集、落地规范和路线、归档和清理。AC-06。

## 9. 复审记录

stage: new | plan_id: PLAN-1128 | plan_revision: r1 | outcome: pass（起草交接） | next: 获实施指令后从 T-01 先证真窗和真实受检 Todo。拟议验证均未执行。

stage: work | plan_id: PLAN-1128 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1128/{auto-lang,auto-ui} | branch: plan-1128-dev | base_commit: AutoLang `7d197e667` / AutoUI `ccecb6aa` | code_commit: AutoLang `7bc38067` / AutoUI `23a46bcf` | dependency_revisions: AutoDown `456c86a` / AutoWeb `0cfc7c7` | task_ids: T-01–T-06 | evidence: 新增目标 `autoscape_native_gallery` 3/3（9.49 s）；受影响目标 `ase_native_todo` 1/1、`autoscape_shell_navigation` 21/21、`ase_m0_sessions` 9/9、`ase_clock_lifecycle` 5/5、`autoscape_autoweb_readonly` 13/13；真窗 A/B/C 与 B3/C3 证据在 `D:/autostack/plan-artifacts/plan-1128/{run-a,run-b,run-c,clean-b,clean-c}/evidence.json`，采样 0 子进程/0 TCP/234.8 MB | blockers: 无 | next_responsible_role: review

T-01 核定：七区内容视口原先把 980 显示模型投影成文字与按钮，不满足 Todo 的真实文本/载荷输入。共享包视图 `selected_package_view()`（同 1112 `ase_m0_sessions_window` 消费面）可直接接入，消息类型 `NodeDesktopMsg` 经 `ShellMsg::Package` 映射；会话层已有 `package_input`/typed 队列。改动面限定在外壳内容视口、会话登记的懒准备与人机输入消息面，未改 980/981 或 ACE/AGE 生产者。数据授予沿 1112 的 `ServiceBinding::with_persistence`（显式既存绝对目录；None=内存），收藏配置根独立。

T-02 计量（真窗 A 档 37 帧）：`session_host.metrics.loads = 0`、`session_host.todo_plan.prepared = false`、`catalog_reads = 3`/`catalog_bytes = 12,145`（三次预览：Todo 教程 README、Todo `src/front/todo_store.at`、Counter `counter-a/main.at`，均 verified=true）；`preview_log` 逐次记录身份/类别/路径/摘要。首次打开（B 档）才 `source_files = 7`/`source_bytes = 25,844`、`source_digest = 482f0c2c…` 与登记一致；准备/装载/挂载时序见 `todo.timings`（B3：2.48 s/1.52 s/0.09 s；C3：1.87 s/1.63 s/0.06 s）。

T-03 持久化复核：B3 关闭后 `todo.json` 含 id0–4（新增 `PLAN-1128 关窗 ✓`），C3 新进程同 config/数据根经收藏重开读回并追加 `关窗重启保留`（id5，next_id=6，Unicode 原样）；两档 `shutdown.done = true`、`cleanup_error = null`、终态 `leases/workers/owners/queued/active = 0`；B3 采样 0 子进程、0 TCP、WorkingSet 234.8 MB。

stage: goal | plan_id: PLAN-1128 | plan_revision: r1 | round: 1 | from: work | to: review | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1128 | commit: AutoLang `7bc38067` / AutoUI `23a46bcf` | next: review

## 10. 待澄清事项

无起草阻塞。T-01 核公共包视图和原生输入接缝、原教程内容、可由实际编译/首次服务请求校验的同源版本身份。若某个共同接口缺失，记录准确路径、owner 和复验条件。

T-01 已核定（见 §9）：共享包视图与 1112 typed 包输入可直接复用；无需上游接口变更。冻结修订 `482f0c2c…` 以真实 013 树为准，日后修改 013 源或教程必须同步更新登记摘要，否则装载/预览会按设计具名拒绝（这正是版本配对的负控语义）。
