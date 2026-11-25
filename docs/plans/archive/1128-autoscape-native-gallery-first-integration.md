---
plan_id: PLAN-1128
status: archived
feature_name: AutoScape 原生 Gallery 首批整合
author: [Codex]
created_at: 2026-11-23
updated_at: 2026-11-25
plan_revision: 1
current_step: 8
total_steps: 8
depends_on: [PLAN-1109, PLAN-1111, PLAN-1112, PLAN-1118, PLAN-1119]
supersedes_spec_components: []
new_spec_components: [docs/specs/ase/native-gallery-integration.md]
touched_goals: [GOAL-010]
affects: [ase, age/autoui-runtime]
---

# [PLAN-1128] AutoScape 原生 Gallery 首批整合

## 0. 变更摘要

2026-11-23 用户确认用现有 ACE/AGE 把 1112 已交的原 Gallery 013 Todo 接入七区 AutoScape。首批目录收 Counter、Clock、Todo，验按需装载、数据重启保存、至少一份真实教程和源码预览与运行版本一致。同步 [ASE 路线](../../design/strategy/ase-m0-delivery-roadmap.md)。当前 0/8，起草而已。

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

本次授权限本计划和路线文档，未启动实施、工作树或构建测试。核对基线 auto-lang `8a52d7364`、auto-ui `40abfb1f`、auto-os `cdb4883`。工作阶段重新锁定各正式提交、工具版本、Schema/ABI/profile、源文件清单及已有测试入口。依据 [Gallery 设计和验收](../../design/strategy/autoscape-native-gallery.md) 和 [模块总览](../../specs/overview.md)。

| 实际接缝 | 现状与本计划职责 |
|---|---|
| [本地七区外壳](../../specs/ase/local-browser-shell.md)、[HTTPS 只读规范](../../specs/ase/autoweb-https-readonly.md) | `AutoscapeHost` 已有统一地址、历史、收藏、撤销。当前外壳冻结 Node/目录/网络文档，Node 视口只投影文字、状态、按钮。Todo 需要接既有包视图及其真实文本/载荷输入。 |
| [1112 原生 Todo](../../specs/ase/native-todo-persistence.md)、[1111 本地绑定](../../specs/ase/local-service-binding.md) | 真实 Store、包 UI、typed 回传、共享 Realm 和独立持久根均已验。当前 `AseSessionHost::with_todo_project` 在登记时读前端源并收集包单元；七区入口须延后此准备工作，沿 `begin_open/mount_open` 的导航代次和容量接同一业务。 |
| [原教程](../../../../auto-ui/examples/ui/013-todo/README.md)、[原包清单](../../../../auto-ui/examples/ui/013-todo/pac.at)、[现行 Gallery 登记](../../../../auto-os/ui-gallery/src/demos-registry.ts) | 真实示例由 AutoUI 013 项目持有；现行登记用于目录与对照。README 有旧的 Vue 说明和源码示例，T-01 按 1112 实际闭包核对并标明适用入口，必要时只更新所用原教程段落。源码预览直接取实际受检输入的作者源。 |
| [AGE 1099](1099-age-av-mixed-showcase.md)、[1075 AV 会话规范](../../specs/ace-migration/m2-age.md) | 1099 可并行推进独立混合场景验收。1128 的固定样本均能消费现有 ACE/AGE，硬依赖表不含 1099。未来混合样例需要 1099 的正式原场景组合、呈现、输入、生命周期接口。 |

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

复用证据（2026-11-25 复审 F-04）：V-01 的后退/前进与 Clock 切回校时不在本计划新增用例内，导航/历史与时钟代码本计划未改；复用 1118 的 `p1118_v03_history_cursor_semantics` 与 `p1118_v04_clock_hidden_zero_dispatch_resume_one_sample`（reviewed commit 上随 `autoscape_shell_navigation` 21/21 复跑通过）。Counter 与 Todo 同窗切换、两页签经收藏跨进程重开由真窗 B3/C3 覆盖；CPU 新用例改为单次 Todo 编译（输入/落盘/终态 与 合法快照恢复 各一案），以满足单案 ≤10 s。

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
  - [✅ 修复重交] F-01 关闭：新增用例按单次 Todo 编译拆分，`p1128_v01_todo_input_persists_and_releases` 与 `p1128_v03_seeded_snapshot_reopens_with_rows` 连跑三次为 2.60/2.63/2.65 s 与 2.46/2.52/2.47 s（≤6 s 目标达成），整目标 4/4 共 8.46 s；Counter 同窗切换与两页签跨进程重开由真窗 B3/C3 承担（§6 复用说明）。原 F-01 的超时组合案已删除，无 ignore/移档。生产代码本修复未改，既有受检目标证据照原提交复用。
- [x] T-06 冻结证据与规范候选
  - owner_stage: work；依赖 T-05。对账运行入口、冻结修订、验收状态和 SD-01/02，记录 Gallery 与混合样例后继的消费接口。AC-01–04。
  - [✅ 修复重交] F-02/F-03/F-04 关闭：两份规范写明 Todo 登记条件性（默认两例、真窗 `--todo-project` 三例）与未登记拒；auto-lang 规范把准备/装载/挂载改为 B3/C3 的区间（1.35–2.48 / 1.52–1.63 / 0.06–0.11 s）；§6 增"复用证据"行，明确后退/前进与 Clock 切回复用 1118 两案（同提交复跑通过、导航/时钟代码未改）。
- [x] T-07 独立复审
  - owner_stage: review；依赖 T-06。核生产入口、受检业务、版本负控和关闭终态，复验关键样例。AC-05。
  - [✅] 复审 pass（`review_scope: final`，2026-11-25，AutoUI `fbb41b47` / AutoLang `2089b679`）：F-01 在空载机复跑 3+3 次合格（v01 2.72/2.95/3.23 s、v03 2.97/3.16/2.78 s，整目标 4/4 10.50 s）；F-02–F-04 文本修订与 §6 映射核对通过；行为与规范无新发现。合并门（冻结并集复跑、规范落地核验、归档清理）留给 T-08。详见 §9。
- [x] T-08 正式落地
  - owner_stage: merge；依赖 T-07 pass。复核冻结职责并集、落地规范和路线、归档和清理。AC-06。
  - [✅] 落地与清理完成（2026-11-25）：双仓 `--ff-only` 合入 AutoUI `74bb8d5f` / AutoLang `c2dc31a5`；冻结受影响目标并集 6/6 目标、53 案通过；规范与路线已落地并核 hash；计划归档至 `docs/plans/archive/`（`status: archived`，归档提交 `446d4957c`/`a02b72974`）；四工作树 guard clean 后移除、两分支删除、组目录删除；`plan-artifacts/plan-1128`（88 文件/1,649,820 字节）折入后删除、registry 已刷新；合并后主检出 smoke `cargo check -p auto-ui-runtime --features ace-bridge` exit 0（101.9 s，期间共享机有他会话 cargo/rustc）。详见 §9 merge 收据。

## 9. 复审记录

stage: new | plan_id: PLAN-1128 | plan_revision: r1 | outcome: pass（起草交接） | next: 获实施指令后从 T-01 先证真窗和真实受检 Todo。拟议验证均未执行。

stage: work | plan_id: PLAN-1128 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1128/{auto-lang,auto-ui} | branch: plan-1128-dev | base_commit: AutoLang `7d197e667` / AutoUI `ccecb6aa` | code_commit: AutoLang `7bc38067` / AutoUI `23a46bcf` | dependency_revisions: AutoDown `456c86a` / AutoWeb `0cfc7c7` | task_ids: T-01–T-06 | evidence: 新增目标 `autoscape_native_gallery` 3/3（9.49 s）；受影响目标 `ase_native_todo` 1/1、`autoscape_shell_navigation` 21/21、`ase_m0_sessions` 9/9、`ase_clock_lifecycle` 5/5、`autoscape_autoweb_readonly` 13/13；真窗 A/B/C 与 B3/C3 证据在 `D:/autostack/plan-artifacts/plan-1128/{run-a,run-b,run-c,clean-b,clean-c}/evidence.json`，采样 0 子进程/0 TCP/234.8 MB | blockers: 无 | next_responsible_role: review

T-01 核定：七区内容视口原先把 980 显示模型投影成文字与按钮，不满足 Todo 的真实文本/载荷输入。共享包视图 `selected_package_view()`（同 1112 `ase_m0_sessions_window` 消费面）可直接接入，消息类型 `NodeDesktopMsg` 经 `ShellMsg::Package` 映射；会话层已有 `package_input`/typed 队列。改动面限定在外壳内容视口、会话登记的懒准备与人机输入消息面，未改 980/981 或 ACE/AGE 生产者。数据授予沿 1112 的 `ServiceBinding::with_persistence`（显式既存绝对目录；None=内存），收藏配置根独立。

T-02 计量（真窗 A 档 37 帧）：`session_host.metrics.loads = 0`、`session_host.todo_plan.prepared = false`、`catalog_reads = 3`/`catalog_bytes = 12,145`（三次预览：Todo 教程 README、Todo `src/front/todo_store.at`、Counter `counter-a/main.at`，均 verified=true）；`preview_log` 逐次记录身份/类别/路径/摘要。首次打开（B 档）才 `source_files = 7`/`source_bytes = 25,844`、`source_digest = 482f0c2c…` 与登记一致；准备/装载/挂载时序见 `todo.timings`（B3：2.48 s/1.52 s/0.09 s；C3：1.87 s/1.63 s/0.06 s）。

T-03 持久化复核：B3 关闭后 `todo.json` 含 id0–4（新增 `PLAN-1128 关窗 ✓`），C3 新进程同 config/数据根经收藏重开读回并追加 `关窗重启保留`（id5，next_id=6，Unicode 原样）；两档 `shutdown.done = true`、`cleanup_error = null`、终态 `leases/workers/owners/queued/active = 0`；B3 采样 0 子进程、0 TCP、WorkingSet 234.8 MB。

stage: goal | plan_id: PLAN-1128 | plan_revision: r1 | round: 1 | from: work | to: review | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1128 | commit: AutoLang `7bc38067` / AutoUI `23a46bcf` | next: review

stage: review | review_scope: final | reviewer_identity: 与实施同一会话（无独立复审上下文；结论由产物、diff 与新跑复验重建，不采信执行者摘要） | plan_id: PLAN-1128 | plan_revision: r1 | outcome: needs_fix | worktree_path: D:/autostack/.wt/lang-1128/{auto-lang,auto-ui} | branch: plan-1128-dev | reviewed_commit: AutoLang `7bc38067bf3193929ef7ac8bdefd773804171ee7` / AutoUI `23a46bcf78d2057eda5c324a8ce1341d9df1470b` | base_commit: AutoLang `7d197e667` / AutoUI `ccecb6aa` | dependency_revisions: AutoDown `456c86a` / AutoWeb `0cfc7c7` | spec_inputs: auto-lang `docs/specs/ase/native-gallery-integration.md` sha256 `4af55ddfaa7dfa1543f8efad58f21be944afc95cac53471e791cbe36ac4249e3`；auto-ui `docs/specs/runtime/ase-m0-frame-consumption.md` sha256 `248957a3a4397f2b4ab7090e6c48aac643814ccc053f15280908efab0eadb945` | acceptance_results: AC-01 pass（行为：三入口同身份/修订、包视图真实输入、Counter 切换；后退/前进与 Clock 切回复用 1118 已跑证据，导航/时钟代码本计划未改）/ AC-02 pass（新跑目录档 0.05 s：loads 0、prepared false、reads 0；真窗 A 证据未变）/ AC-03 pass（B3/C3 未变证据：跨进程读回、终态 0/0/0、cleanup_error null）/ AC-04 partial（行为与负控 pass；规范条件性与计时区间待修，F-02/F-03） | pending_closeout_gates: F-01 修复后的复验；merge 的冻结职责并集、规范落地、归档与清理 | findings: F-01 blocking/F-02 low/F-03 low/F-04 low（见下） | evidence: 两树在复审基线均 clean 且 HEAD 与 work 交接一致；疑点未改代码零漂移 | next: work

**F-01（blocking，2026-11-14 新用例 ≤10 s 硬规则）**：新增 `p1128_v01_todo_input_persists_and_counter_switch_keeps_state` 超限。复放命令 `cargo test -q -p auto-ui-runtime --features ace-bridge --test autoscape_native_gallery p1128_v01 -- --test-threads=1`（`ACE_NODE_DESKTOP_PREPARED_RUSTC` 已预置；debug/incremental）。观察：工作阶段 7.48 s，本复审隔离首跑 10.49 s，同一命令连续三次 12.75 / 13.85 / 11.41 s，已超 10 s。对照：同文件 `p1128_v02` 0.05 s、`p1128_v04` 1.01 s 合格。该 case 内含三次 Todo/Counter 编译与两次宿主重开；共享机负载下无余量。直接要求：削减/拆分，使每个新增 case 单次 ≤10 s 且连续 3 次复验合格（目标 ≤6 s 留余量），并把每案实测时间与新行为写入 §9；Counter 切换与跨进程恢复可分别由真窗 B3/C3（已在案）与单编译恢复 case 承担，禁止靠 ignore/移档规避。

**F-02（low，知识增量准确性）**：`native-gallery-integration.md` 称目录"首批三条登记"为无条件现状；实际 `AutoscapeHost::new()`（未传 `--todo-project`）只登记 Counter/Clock，Todo 需 `with_todo_project`（真窗 `--todo-project/--todo-code-root`）。要求规范写明条件性与失败边界，不改行为。

**F-03（low，知识增量准确性）**：同一规范用单次数字（准备 1.35 s/装载 1.54 s/挂载 0.11 s）而真窗 B3/C3 为 2.48/1.52/0.09 s 与 1.87/1.63/0.06 s。要求改成区间并注明档位来源（`todo.timings`）。

**F-04（low，证据映射）**：V-01 明示包含"后退/前进、Counter 输入及 Clock 切回校时"；§9 只写了 Counter 切换。要求在本计划证据映射中明确记录复用 1118 的 `p1118_v03_history_cursor_semantics` 与 `p1118_v04_clock_hidden_zero_dispatch_resume_one_sample`（同 HEAD 已复跑通过、相关代码零改动），避免下次复审重复推断。

复审计时与范围表（本会话实跑；既有目标沿用同一 reviewed_commit 的 work 证据，代码/依赖/配置在该提交后未变）：

| 范围 | 命令 | 结果 |
|---|---|---|
| 新增 `p1128_v02` | 见上（--test-threads=1） | pass，0.05 s |
| 新增 `p1128_v01` | 同上 | pass 但 10.49 / 12.75 / 13.85 / 11.41 s → F-01 |
| 新增 `p1128_v04` | 同上 | pass，1.01 s |
| 受影响目标 | work 收据同提交证据 | 复用（代码未变）：`ase_native_todo` 1/1、shell 21/21、sessions 9/9、clock 5/5、autoweb 13/13 |
| 文档检查 | `python scripts/spec-lint.py` | 4 个既有错误（ase/ace-migration/design/history 缺 project.md，master 基线同）；本计划文档 0 新增警告；新规范 4 个链接全部可解析 |

stage: goal | plan_id: PLAN-1128 | plan_revision: r1 | round: 2 | from: review | to: work | status: executing | outcome: needs_fix | worktree: D:/autostack/.wt/lang-1128 | commit: AutoLang `7bc38067` / AutoUI `23a46bcf` | next: work

stage: work | plan_id: PLAN-1128 | plan_revision: r1 | outcome: pass（修复重交） | worktree_path: D:/autostack/.wt/lang-1128/{auto-lang,auto-ui} | branch: plan-1128-dev | base_commit: AutoLang `7bc38067` / AutoUI `23a46bcf`（复审基线） | code_commit: AutoLang `2089b679` / AutoUI `fbb41b47` | dependency_revisions: AutoDown `456c86a` / AutoWeb `0cfc7c7` | task_ids: T-05/T-06（F-01–F-04） | evidence: 新目标 4/4 共 8.46 s；`p1128_v01` 2.60/2.63/2.65 s、`p1128_v03` 2.46/2.52/2.47 s（各三次）、`p1128_v02` 0.01 s、`p1128_v04` 0.83 s；rustfmt --check 通过 | blockers: 无 | next_responsible_role: review

修复闭合行（finding → invariant → 修复与永久 case → 当前结果 → 余量）：

- **F-01（≤10 s）**：新用例 ≤10 s 且有余量。超时案拆为 `p1128_v01_todo_input_persists_and_releases`（单次 Todo 编译：输入→新增→受检 Store→关窗 `todo.json` rows/next_id=5→终态 0/0/0）与 `p1128_v03_seeded_snapshot_reopens_with_rows`（单次编译：显式根合法快照 `next_id=4`、Unicode 行由新宿主读回，读取零写入）。Counter 同窗切换/两页签收藏跨进程重开保留在真窗 B3/C3（已在案）。三次连跑均 2.46–2.65 s，整目标 8.46 s；无 ignore/移档、无样本削减（对照快照仍断言行、计数、终态）。被删组合案的抗回归断言已分别保留。
- **F-02/F-03/F-04（知识增量/映射）**：两份规范已写明条件性登记与未登记拒；auto-lang 规范计时改为三档区间并注明 `todo.timings` 来源；§6 记录复用 1118 的 `p1118_v03_history_cursor_semantics` 与 `p1118_v04_clock_hidden_zero_dispatch_resume_one_sample`（同基线已随 shell 目标 21/21 通过，导航/时钟代码本计划零改动）。

本修复只改测试与规范，生产代码与依赖未变；受影响目标（`ase_native_todo`、`autoscape_shell_navigation`、`ase_m0_sessions`、`ase_clock_lifecycle`、`autoscape_autoweb_readonly`）在同一生产提交 `fbb41b47` 上无需重跑，沿用 work 收据。统一回归门仍归复审/merge。

stage: goal | plan_id: PLAN-1128 | plan_revision: r1 | round: 3 | from: work | to: review | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1128 | commit: AutoLang `2089b679` / AutoUI `fbb41b47` | next: review

stage: review | review_scope: final | reviewer_identity: 与实施同一会话（无独立复审上下文；结论由 diff、规范与空载复跑重建，不采信执行者摘要） | plan_id: PLAN-1128 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1128/{auto-lang,auto-ui} | branch: plan-1128-dev | reviewed_commit: AutoUI `fbb41b47673b6d4efa22fe48290f2a10eb9f9f6f` / AutoLang `2089b6793e054fa17166e541492861f3ca46c4fa` | base_commit: 修复基线 AutoUI `23a46bcf` / AutoLang `7bc38067`；原始基线 AutoUI `ccecb6aa` / AutoLang `7d197e667` | dependency_revisions: AutoDown `456c86a` / AutoWeb `0cfc7c7` | spec_inputs: auto-lang `docs/specs/ase/native-gallery-integration.md` sha256 `365e51897aec43ecff652effaa6425b574ce8ea55a22ddeb317a68dba1e042ec`；auto-ui `docs/specs/runtime/ase-m0-frame-consumption.md` sha256 `9426b43eaed3e2dd144e770b7e2bbfb7252e6089e55623f224ef2d338255ce91` | acceptance_results: AC-01 pass（三入口同身份/修订、包视图真实输入、受检回传与帧回读；Counter 同窗切换由真窗 B3、后退/前进与 Clock 切回复用 1118 同基线 21/21 证据，导航/时钟代码零改动）/ AC-02 pass（目录档 0.01 s 零装载；真窗 A 未变）/ AC-03 pass（v01 落盘 rows/next_id=5 + 终态 0/0/0；v03 合法快照新宿主读回、零写入；真窗 B3/C3 两进程读回未变）/ AC-04 pass（教程/源码/闭包修订核验、篡改/缺失/越界/闭包漂移负控；规范条件性与区间已修）/ AC-05 pass（本记录） | pending_closeout_gates: merge 的冻结受影响目标并集复跑（auto-ui `autoscape_native_gallery` + `ase_native_todo` + `autoscape_shell_navigation` + `ase_m0_sessions` + `ase_clock_lifecycle` + `autoscape_autoweb_readonly`；auto-lang 仅文档，无固定组触面）、规范落地与路线链接核验、归档、worktree 清理、plan-artifacts 折入删除 | findings: 无（F-01–F-04 关闭，无新发现） | evidence: 见下计时表与复用账 | next: merge

复验范围（check → finding/invariant）：F-01 计时 → 新用例 ≤10 s 且余量（复跑 3+3 次 + 整目标）；F-02/F-03 → 规范条件性与计时区间文本；F-04 → §6 复用映射与 1118 两案；另核 spec 链接、`spec-lint`（本计划文档 0 新增警告，4 个既有错误与 master 基线一致）、GOAL-010 存在、两树 clean 且 HEAD 等于交接提交、无 legacy ledger 写入。

计时表（本复审会话，`cargo test -q -p auto-ui-runtime --features ace-bridge --test autoscape_native_gallery <case> -- --test-threads=1`，debug/incremental，`ACE_NODE_DESKTOP_PREPARED_RUSTC` 预置）：

| 范围 | 空载复跑 | 结论 |
|---|---|---|
| 整目标（4 案） | 10.50 s | pass |
| `p1128_v01_todo_input_persists_and_releases` | 2.72 / 2.95 / 3.23 s | pass（单次 Todo 编译） |
| `p1128_v03_seeded_snapshot_reopens_with_rows` | 2.97 / 3.16 / 2.78 s | pass（单次 Todo 编译） |
| `p1128_v02` / `p1128_v04`（对照，未改） | 0.01 s / 0.83 s（前次，同提交） | pass |

环境归因（保留原记录，不充 PASS）：首次复跑时另一会话的 `rustc` 仍在编译（实测该进程 237 s CPU），同命令出现整目标 11.23 s、`v01` 12.54 s 及一次 51.21 s 超时；按测试纪律等待构建结束后空载重跑，上表为有效结果。该波动属共享机资源竞争，不判代码缺陷；后续复跑须先确认无其他 cargo/rustc 作业。

复用账：生产代码与依赖自 `fbb41b47` 起未变（本修复仅测试与规范），受影响既有目标沿用 work 收据（`ase_native_todo` 1/1、shell 21/21、sessions 9/9、clock 5/5、autoweb 13/13）；真窗 A/B/C 与 B3/C3 证据未受影响，继续有效。

stage: goal | plan_id: PLAN-1128 | plan_revision: r1 | round: 4 | from: review | to: merge | status: reviewed | outcome: pass | worktree: D:/autostack/.wt/lang-1128 | commit: AutoLang `2089b679` / AutoUI `fbb41b47` | next: merge

stage: merge | checkpoint: prepared | plan_id: PLAN-1128 | plan_revision: r1 | outcome: pass | reviewed_commit: AutoUI `fbb41b47` / AutoLang `2089b679` | delivery_commit: AutoUI `74bb8d5f` / AutoLang `c2dc31a5` | rebase_mapping: AutoUI `fbb41b47`→`b54a82e6`→`74bb8d5f`；AutoLang `2089b679`→`ea8e5d0a`→`c2dc31a5`（两次基面前移，range-diff 双仓逐提交全等） | dependency_revisions: AutoDown `456c86a` / AutoWeb `0cfc7c7` | gate: 冻结受影响目标并集在交付身份 AutoUI `b54a82e6` 实跑（`--test-threads=1`）：`autoscape_native_gallery` 4/4 8.75 s、`ase_native_todo` 1/1 9.89 s、`autoscape_shell_navigation` 21/21 1.72 s、`ase_m0_sessions` 9/9 2.32 s、`ase_clock_lifecycle` 5/5 2.18 s、`autoscape_autoweb_readonly` 13/13 25.62 s；之后两次基面前移仅文档（UI `e6dec55a..24e552b5`、Lang `673249c3d..e8d97eff`），补丁全等，证据按未变输入复用 | spec_inputs: auto-lang `docs/specs/ase/native-gallery-integration.md` sha256 `365e51897aec43ecff652effaa6425b574ce8ea55a22ddeb317a68dba1e042ec`；auto-ui `docs/specs/runtime/ase-m0-frame-consumption.md` sha256 `9426b43eaed3e2dd144e770b7e2bbfb7252e6089e55623f224ef2d338255ce91` | next: landed

stage: merge | checkpoint: landed | plan_id: PLAN-1128 | plan_revision: r1 | outcome: pass | delivery_commit: AutoUI `74bb8d5f` / AutoLang `c2dc31a5` | method: 双仓 `git merge --ff-only plan-1128-dev`，无合并提交；落地后默认分支 tip 等于交付提交 | next: canonical_verified

stage: merge | checkpoint: canonical_verified | plan_id: PLAN-1128 | plan_revision: r1 | outcome: pass | source_identity: AutoLang `docs/specs/ase/native-gallery-integration.md` `365e5189…`、路线 r10 与 Gallery 设计已落地；AutoUI `docs/specs/runtime/ase-m0-frame-consumption.md` `9426b43e…`、`src/ui/ase_gallery.rs` 与测试目标 `autoscape_native_gallery.rs` 已在默认分支 | no_impact: 无（SD-01/02 均为新增/修订，已核） | next: archived

stage: merge | checkpoint: archived | plan_id: PLAN-1128 | plan_revision: r1 | outcome: pass | completion_kind: delivered | archive_path: `docs/plans/archive/1128-autoscape-native-gallery-first-integration.md` | bookkeeping: 计划移入 `archive/`、`status: archived`、计划内相对链接 +1 级、路线/Gallery 设计改指归档路径并登记 8/8；docs 随本提交入库 | pending: 四工作树清理、plan-artifacts 折入删除、registry 刷新 | next: cleaned

stage: merge | checkpoint: cleaned | plan_id: PLAN-1128 | plan_revision: r1 | outcome: pass | delivery_commit: AutoUI `74bb8d5f` / AutoLang `c2dc31a5` | archive_commit: `446d4957c`（move）+ `a02b72974`（收据/状态/链接） | cleanup: `wt-guard.ps1` 对 auto-lang/auto-ui/auto-down/auto-web 四树均 `clean`（无 reparse point）；四工作树移除、`plan-1128-dev` 两仓删除（was `c2dc31a5e` / `74bb8d5f`）、组目录 `D:/autostack/.wt/lang-1128` 删除；`plan-artifacts/plan-1128` 折叠后删除（88 文件 / 1,649,820 字节），registry `merge_closeouts` 追加 `auto-lang/PLAN-1128`（deleted, delivered/archived, worktrees_removed=4），`last_merge_closeout`/`last_refresh` 已更新 | holds: 无 | landing_check: 合并后主检出 `cargo check -q -p auto-ui-runtime --features ace-bridge` exit 0（101.9 s；共享机同期有他会话 cargo/rustc，按环境记录）；auto-lang 侧仅文档、无语言代码改动，`auto` 二进制无陈旧问题（未重建，属部署观察非本计划交付范围） | task_ids: T-08 / AC-06 | next: done

批次回归到期检查：`docs/plans/.last-batch-regression.json` 记 `last_covered_plan_id=1126`、`2026-11-23T00:03:39Z`；本计划落地时已 >48 h 且其后有多次合并（含本次双仓 landings），**批次门已到期**。该门是主检出单实例的周期任务（`/auto-plan:regress`），不属本计划身份，也不在本次合并窗口内改语言代码；记录为待执行周期门，未以 PASS 冒充。窗口内另有他会话未提交的 docs/plans WIP 与 1136/1137 草稿，未纳入本计划提交。

stage: goal | plan_id: PLAN-1128 | plan_revision: r1 | round: 5 | from: merge | to: done | status: archived | outcome: pass | worktree: 无（已清理） | commit: AutoLang `c2dc31a5` / AutoUI `74bb8d5f`（归档文档 `a02b72974`） | next: done

## 10. 待澄清事项

无起草阻塞。T-01 核公共包视图和原生输入接缝、原教程内容、可由实际编译/首次服务请求校验的同源版本身份。若某个共同接口缺失，记录准确路径、owner 和复验条件。

T-01 已核定（见 §9）：共享包视图与 1112 typed 包输入可直接复用；无需上游接口变更。冻结修订 `482f0c2c…` 以真实 013 树为准，日后修改 013 源或教程必须同步更新登记摘要，否则装载/预览会按设计具名拒绝（这正是版本配对的负控语义）。

2026-11-25 复审打回（F-01–F-04，见 §9）：无需用户裁定；work 按 F-01 拆分/削减新增用例并连续三次复验计时，按 F-02–F-04 修订规范条件性、计时区间与复用证据映射，然后回到复审。复审基线 AutoUI `23a46bcf` / AutoLang `7bc38067` 冻结不变，修复提交在其上增量。

2026-11-25 修复重交：F-01–F-04 已闭合（行内证据见 §9 work 修复收据）；修复只改测试与规范，生产代码未变。待复审在 AutoUI `fbb41b47` / AutoLang `2089b679` 上确认单案计时与文档修订。

2026-11-25 复审 pass：F-01–F-04 关闭、无新发现；空载复跑的单案计时为 2.72–3.23 s 与 2.78–3.16 s，整目标 10.50 s。共享机并发构建期间的一次 12.54 s/超时已按测试纪律判为环境归因并保留记录。T-08 合并门（冻结并集复跑、规范落地核验、归档与清理）待执行。
