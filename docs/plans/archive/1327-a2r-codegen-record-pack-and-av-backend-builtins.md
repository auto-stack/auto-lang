---
plan_id: PLAN-1327
status: archived                # drafting → executing → execution_done → reviewed → archived
feature_name: a2r-codegen-record-pack-and-av-backend-builtins
author: []
created_at: 2026-12-10
updated_at: 2026-12-11
plan_revision: 3
depends_on:
  - archive/1321-ace-a2r-widget-http
  - archive/1322-a2r-dynamic-list-recovery
  - archive/1326-a2r-desktop-dyn-display

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: []
touched_goals: []             # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: [a2x-rust, ace-core, ace-av-core, ace-av, ace-native, ace-stdlib]
current_step: 10
total_steps: 10
---

# [PLAN-1327] a2r-codegen-record-pack-and-av-backend-builtins

## 0. 变更摘要

2026-12-10 r1。以当前 `auto-lang` 主干基线（本地已完成 `0dd7f876` `auto.http.*` 准入与降阶、`3672c3a4` `Dyn -> List`/数值恢复、`2e94fabd` `A2xDyn`/`A2xList` 所有权借用 + `a2x_str_display_dyn` + 裸 `[]` 模型字段推断扩展，28 应用 A2R 通过率已由 4/28 推至 5/28）为起点，集中收口三批共用编译器与后端原语能力：① A2R 前端剩余 `rustc` 代码生成缺陷、widget intrinsic 与 `use-after-move`；② 具名 `record -> A2xDyn` 打包与 `seed` record payload；③ `ACE/AV` 进程内后端缺失宿主原语（同时服务 AV 与 A2R 双轨）。

2026-12-11 r3。用户授权本计划增设 Phase 4，承接原完整固定回归的全部 27 项失败，并将 AC-01 改为同配置基线对照与零新增失败。保留全部原始收据，复跑与复审通过后交付。

## 1. 目标

修复 28 应用 A2R 审计暴露的共享编译器与宿主阻断，冻结当前交付的代码与验证基线。应用源码与后端源码兼容项由 [AutoOS PLAN-096](../../../../auto-os/docs/plans/096-os-apps-source-cleanup-and-config-backend.md) 跟进，生成 Rust 的冷编译超时由 [PLAN-1328](../1328-a2r-module-size-and-compile-time.md) 跟进。

## 2. 架构方案

- **Phase 1（`crates/a2x-rust` 局部代码生成收口）**：修复残余 Rust 类型/生命周期错配（`E0308`/`E0596`/`E0106`）、补齐未路由的 `auto.widget.*` 内建并修正最后 1 处 `use-after-move`。
- **Phase 2（`crates/a2x-rust` 具名 `record` 动态互操作）**：在 `pack_to_dyn` 与 `a2r.module.payload` 为具名 `record` 合成字段级 `A2xDyn::Object` 打包助手及 seed 载体，守住 `COLL_TRAPS_FROZEN` 冻结契约与嵌套引用边界。
- **Phase 3（`crates/core` + `crates/av-core` ACE/AV 后端原语对齐）**：为进程内受检后端 `back/api.at` 补齐缺失宿主原语（`json.*`、`http`、`fs.write`、`sys.*`、`auto.env`），与 [AutoUI `av_backend`](../../../../auto-ui/crates/auto-ui-runtime/src/ui/) 调度对齐。

- **Phase 4（AutoLang 固定组基线修复）**：27 项全部纳入本计划。逐项用当期主线和候选取证，修复仍可复现的问题，以原用例和配置验收。

## 3. 需求分析与背景调查

- **并发边界与去重约定**：
  - [PLAN-1326](1326-a2r-desktop-dyn-display.md)（`archived`）已交付动态值 `TextDisplay`；本计划在 `030-video-player`/`029-photo-gallery` 动工前先核对 `PLAN-1326` 合入状态，避免在 `lower_coll.rs` 同一函数重复编辑。
  - [PLAN-1323](1323-a2r-editor-host-and-a2py-catalog.md)（`archived`）已交付编辑器宿主，实机探针同时覆盖 `auto.widget.console.clear.v1`。本计划按原验收合同核对应用的控制台和时钟调用，开始修改前先核对现有接线。
  - 本仓本地基线 `0dd7f876`/`3672c3a4`/`2e94fabd` 已落地 [PLAN-1321](1321-ace-a2r-widget-http.md) 与 [PLAN-1322](1322-a2r-dynamic-list-recovery.md) 的核心 A2R 能力，本计划不重复造轮子。
- **审计证据（`auto-os` 28 应用 120s 审计最新 23 个失败项中的语言/编译器侧清单）**：
  - `rustc` 报错（4）：`030-video-player`（`E0308`）、`029-photo-gallery`（`E0308`）、`026-database`（`E0596`）、`auto-get`（`E0106`）。
  - 缺失 widget intrinsic（2）：`jade-edit`（`auto.widget.console.clear.v1`）、`017-chat`（`auto.widget.time.now-ms.v1`）。
  - 残余 `use-after-move`（1）：`016-calendar`（`l34___age_hl_0_46_1_cur_due`）。
  - `record -> A2xDyn` & `seed` record（4）：`014-weather`、`027-file-manager`、`024-charts`（`cannot pack record into A2xDyn`）；`023-realworld`（`seed field st_me has type User`）。
  - ACE/AV 后端原语（4）：`auto-musk`、`jade-garden`（`json.type_of/get/len/get_at` + 后端 `http`）、`031-paint`（`fs.write`）、`025-sys-monitor`（`sys.*`）、`036-tetris`（`auto.env`）——共 5 个前端已过关但停在 `back/api.at` 的应用。

## 4. 详细设计

### T-01（Phase 1）：A2R 前端残余 codegen、widget intrinsic 与 `use-after-move`
- 在隔离 worktree 检查并修复 `030-video-player`（`E0308`，核对 `PLAN-1326` 后余项）、`029-photo-gallery`（`E0308`）、`026-database`（`E0596`）、`auto-get`（`E0106`）。
- 在 `crates/a2x-rust` 接入 `auto.widget.console.clear.v1` 与 `auto.widget.time.now-ms.v1` 的 host intrinsic 降阶/trampoline，并补 `auto-ui` guest 桥接校验。
- 诊断并修复 `016-calendar` `cur_due` 在分支循环交界的误判 `use-after-move`。

### T-02（Phase 2）：具名 `record -> A2xDyn` 打包与 `seed` record payload
- 在 `crates/a2x-rust/src/lower_coll.rs` 与 `print.rs` 为具名 `Ty::Record(id)` 生成 `a2x_dyn_pack_<Rec>` 辅助函数：构造 `A2xObject` 并逐字段经 `pack_to_dyn`（或递归 pack）写入，返回 `A2xDyn::Object(...)`；支持标量/文本/列表/嵌套记录并保持 `COLL_TRAPS_FROZEN` 不动。
- 在 `a2r.module.payload` 扩展 `seed` 对具名 record 字段（如 `023-realworld` `st_me: User`）的支持与往返编码。

### T-03（Phase 3）：ACE/AV 后端宿主原语补齐（双轨共用）
- 在 `crates/core` 与 `crates/av-core` 为受检 ACE/AV 后端补齐：
  - `json.type_of` / `json.get` / `json.len` / `json.get_at` 与后端 `http` 方法（解除 `auto-musk`、`jade-garden` 阻断）
  - `fs.write`（解除 `031-paint` 阻断）
  - `sys` 模块采样原语（`processes` / `disks` / `users` / `kill` 等，解除 `025-sys-monitor` 阻断）
  - `auto.env` 模块（解除 `036-tetris` 阻断）

### T-06 至 T-10（Phase 4）：主线基线修复

27 项 ID 和原收据见 `D:/autostack/plan-artifacts/plan-1327/review-fixed-coverage.md`。正式比较以实施时冻结的主线和重新同步的候选为准。

| 任务 | 原失败数 | 涉及路径与关闭条件 |
| --- | ---: | --- |
| T-06 | 2 | `crates/a2x-rust/src/{provider,coll}.rs`。`wave9b_1278` 和 `wave9c_1279` 的普通包 A2R 实际编译与执行通过。保留集合 trap、产物身份规则和语言运行时 trait 实现。 |
| T-07 | 3 | `crates/collections-runtime` 与 `crates/native`。SQLite `__chkstk` 和 PLAN-1243 两项 PE 审计按原 Debug/no-CRT 路径复验，保留 API 授权、导入政策、provider 查找顺序与拒绝断言。 |
| T-08 | 2 | 校对标准库实际 FFI 模块、用例期望及 API 生成输入，复验 FFI 覆盖及 `gen_ace_stdlib_api_docs.py --check`。 |
| T-09 | 13 | `ace-source`、`ace-av` 的 AGE 源绑定、布尔分支、实例调用和 2D 图形端口。逐类确定现行合法输入和拒绝规则，保留原测试意图及正负对照。与在途 PLAN-1334 的普通包推导改面互相避让。 |
| T-10 | 7 | AV 密码学、摘要及集合墙钟预算。用同一 Debug 配置和原预算拆批对照，修复稳定超时和可证实的资源竞争，保留输入、断言及时间上限。 |

### 规范增量

- **SD-01**：在 docs/specs/ace-migration/m2-autoui.md 补充受检 A2R 具名记录与动态值、JSON seed 及宽 handler 调用契约。原有短 handler 符号继续用于最多六个调用字。关联 AC-01、AC-02。
- **SD-02**：同一桌面规范补充 merged AV 后端承载的 JSON 文本与宿主操作，以及 HTTP、系统操作挂起后的续跑。关联 AC-01、AC-03。交付不宣称剩余应用已达到首帧。

## 5. 测试设计

- **AutoLang 固定回归**：cargo t ace-source ace-av ace-a2x ace-rust-lowering 使用固定组并集。先显式准备 debug 工具和归档，再执行冻结收据。Rust 元数据、动态库往返、释放检查等需构建的专项回归单独测量。
- **宿主集成测试（`auto-ui`）**：`cargo test --offline -p auto-ui-runtime --features ace-bridge --lib ui::ace_a2r_guest` 与 `av_backend`。
- **端到端基线门（`auto-os`）**：重编并盖章 `auto-os/.auto/ace-candidate/`（`auto-ui-tool.exe` + `ui-desktop.exe --features ace-min`），运行 `python scripts/tests/test_v_neg_and_ba01.py`（5/5）与 28 应用 A2R 审计脚本。

## 6. 验收标准

- **AC-01**：以同配置对照当前主线和冻结候选。完整 AutoLang 固定组按原选择取得终态，候选零新增失败，既有失败诊断与触发阶段可对账。AutoUI A2R guest 与新增受检后端用例通过。保留原始组收据、超时、失败、排除及后续补跑证据，`COLL_TRAPS_FROZEN` 不变。组时限导致的未到达可从同一准备归档补齐终态，保留原始组退出状态。
- **AC-02**：Phase 1 目标（`030`、`029`、`026`、`auto-get`、`jade-edit`、`017`、`016`）全部跨过当前前端阻断；Phase 2 目标（`014`、`027`、`024`、`023`）全部跨过 `record` 打包/`seed` 阻断。
- **AC-03**：Phase 3 目标（`auto-musk`、`jade-garden`、`031-paint`、`025-sys-monitor`、`036-tetris`）跨过 `back/api.at` 原语阻断。
- **AC-04**：盖章候选在固定的 28 个 app pin 上完成全量审计，所有工具通过 SHA-256，提交回读 verified，V-NEG/B-A01 5/5，保留实际首帧计数和逐应用失败。全通目标由 [AutoOS PLAN-096](../../../../auto-os/docs/plans/096-os-apps-source-cleanup-and-config-backend.md) 与 [PLAN-1328](../1328-a2r-module-size-and-compile-time.md) 推进，Minesweeper 的全量首帧波动纳入 PLAN-096 的回归证据。

- **AC-05**：Phase 4 的 27 项逐项关闭，证据为保留原条件的复跑通过，或主线已修复后候选在同条件下保持通过。用例身份或载体更新时记录映射、原始失败和等价行为断言。覆盖、预算或拒绝规则调整须有合同依据。

## 7. 执行步骤

- [x] **T-01**（Phase 1）修复 `a2x-rust` 剩余 4 个 `rustc` 错（`E0308`/`E0596`/`E0106`）、接入 `console.clear`/`time.now-ms` intrinsic 并修复 `016-calendar` `use-after-move`。
- [x] **T-02**（Phase 2）实现具名 `record -> A2xDyn` 打包合成与 `seed` record 字段支持，并补齐单测。
- [x] **T-03**（Phase 3）在 `ace-core` / `ace-av-core` 补齐 `json.*` + 后端 `http`、`fs.write`、`sys.*`、`auto.env` 受检后端原语（先做并发边界核查后再改共享表）。
- [x] **T-04** 执行完整固定组并集、AutoUI A2R guest 和后端回归，读回复审基线与实际运行结果。
- [x] **T-05** 核对冻结候选、V-NEG/B-A01 与 28 应用完整审计，记录两个后续计划的交接。复审通过后合入并归档。

- [x] **T-06**（Phase 4）修复两项 A2R 包集合运行时失败，完成 AC-05 对照。
- [x] **T-07**（Phase 4）修复三项 Windows 原生链接和 PE 审计失败，完成 AC-05 对照。
- [x] **T-08**（Phase 4）修复标准库 FFI 覆盖与生成 API 文档漂移，完成 AC-05 对照。
- [x] **T-09**（Phase 4）修复 13 项 AGE/AV 绑定和图形失败，完成 AC-05 对照。
- [x] **T-10**（Phase 4）修复或以同条件证实关闭七项预算失败，完成 AC-05 对照。

## 8. 复审记录

2026-12-10 · `stage: new | plan_id: auto-lang/PLAN-1327 | plan_revision: 1 | status: drafting`。建立时已核对并发在途计划 `PLAN-1326`（`executing`）与 `PLAN-1323`（`drafting`）之改面边界。

2026-12-10 · `stage: work | status: executing`。用户授权本聊天实施。执行分支 `codex/lang-1327-a2r-codegen`，工作树 `C:/Users/zhaop/.codex/worktrees/lang-1327/auto-lang`，基线 `b7e8fa5665`。开工时未发现其他 PLAN-1327 实施分支、工作树或在途聊天。AutoOS PLAN-096 仍为 `drafting`，AC-04 等待其落地。

2026-12-10 · 进度记录。AutoUI 配套工作树 `C:/Users/zhaop/.codex/worktrees/lang-1327/auto-ui`，分支 `codex/ui-for-lang-1327`，基线 `4a6de6674979fc9f5c8cf259e94499d98577af6f`。AutoOS 合成基线 `1945bd6eb39ec9f660ea7be2990e4b33753d636b`，28 个 active repo 的 `pac.at` 齐全。独立 Reader PLAN-012 工作树也在改 `av_backend` 的文件响应边界，双方代码留在各自分支，合入前需按主干重放并复验。

- T-01 原封阻断复查。既有 PLAN-1323 工具上，Chat、Database 和 AutoGet 越过前端，分别在 `back::repository` 源语法、`back::db` 未知模块 `auto`、`back/api.at` 源语法停住。Calendar 和 Jade Edit 越过原编译器诊断，分别在 `OpenEdit` 11 字和 `St_DraftSettleOf` 8 字传参处达到旧调用槽上限。此结果使用单独的诊断探针，正式候选和全量通过数待审计。另见材料 `phase1-plan1323-app-probe/probes.json`。
- T-02 编译器实现 `55bb7060ef`。保留小载荷入口并使用受检记录布局为 seed 解码 JSON。两组产物显式准备后，`plan1074_event_module` 7 通过、4 个显式构建项排除，运行 0.239 秒；`plan1217_recursive_records` 3 通过，运行 2.525 秒；显式 `record_seed_and_pack_round_trip` 通过，DLL 构建、加载、调用及清理共 0.742 秒。首次 fixture 使用了包模式之外的 record 别名语法，修正后第二次显式构建暴露了 record 全局读绑定和写回所有权，修复后二进制往返断言通过。Windows 链接副产物已纳入测试路径清理。四个 app 的首帧仍待核对。
- 材料目录 `D:/autostack/plan-artifacts/plan-1327/` 已登记，包含定向日志及固定源码和 gitlink 的审计入口 `run-audit.py`。

2026-12-10 · 兼容实现与定向复测。AutoLang `1e9feba210`、`ead7bc1780`、`d1fa30c1f1` 和 AutoUI `0dcc56c0`、`7f1fde31`、`33b86900` 为本轮候选输入。宽 handler 使用单独的数组帧符号，原有短入口继续由既有直接调用承载。首次宽帧真 DLL 构建发现 T-02 的非法文本载荷分支错误引用标量运行时没有的 `DynType`，已改用共有的 `Foreign` 错误，等待新产物复验宽帧。

- 受检 AV 后端两个定向用例验证 JSON 片段、临时文件、环境读取和真实回环 HTTP 418 状态及正文。最初 HTTP 回环 fixture 在 Windows 上偶发读到 TCP 重置或 `WouldBlock`。完整读完请求头并把 accepted socket 切回阻塞模式后，同一运行时二进制重新链接 fixture 三轮均通过，每轮 0.760、0.450、0.410 秒。最后一项 fixture-only 调整在候选 pin 冻结后验证，待当前候选审计读取完成再落入测试源码。
- 扩展到 `av_backend` 测试文件时，既有 12 示例中的 `017-chat` 在 `pub` 处被拒。用前一版 AutoUI 已保留库调用相同入口与相同示例路径复现了同一 span 和诊断，见 `base-chat-demo.log`。Sys Monitor 的 `sys.*` 采样和 kill 已在原共享宿主桥，不需要重复接线。
- 候选构建开始前将 app、依赖仓和 AutoOS 提交写入材料目录。构建完成后再次对账并由 `ui-desktop --ace-stamp-candidate` 为每个二进制写 SHA-256。第一轮候选冻结后发现标量 seed 缺陷，终止自己的未盖章构建并保留首轮输入，使用上述提交重新开始候选构建。

2026-12-11 · 首轮 28 个 active ACE App 均有终态，输入回读 `verified`，耗时 1092.203 秒。三候选二进制 SHA-256 匹配，V-NEG/B-A01 5/5。首帧 6/28，和 PLAN-1326 的原始同口径 6/28 持平。新增 Paint、Syslog，通过集合掉出 Minesweeper、Sys Monitor。Launcher 和 Jade Edit 达到 240 秒启动上限。Calendar 通过旧移动诊断和 11 字派发上限后，停在后端 `back::db` 的 `auto` 模块导入。Charts 与 RealWorld 也越过原来具名记录与 seed 阻断，停在各自后端源绑定。见材料 `audit-28-first-candidate.md` 与 `audit-28/report.json`。

- AutoMusk 与 Sys Monitor 发生同一运行形态，宿主同步等待拖过 AV 的 2 秒执行片。AutoUI `06567f76` 由后台线程执行网络及系统采样，沿现有挂起/续跑机制，job 由当次后端请求持有。延迟 2.2 秒的回环响应正确回传 418 和正文，另一个 JSON/文件/环境用例通过，两个新用例合计 2.33 秒。全 `av_backend` 文件 5 通过、1 个既有 Chat 示例源码拒绝，4.97 秒。
- AutoLang `8023082a24` 在只读动态形参上保持调用者句柄，解决 Weather 的 Rust 按值误移动。File Manager 触发动态值恢复到具名 record，改为与 seed 共用受检布局解码器。事件模块日常用例 7 通过、4 个显式构建用例单独执行且 4/4 通过，共 2.38 秒。具名记录用例覆盖 `record → JSON → record`、seed 和原记录继续可读。已核对 `COLL_TRAPS_FROZEN` 原文一致。宽 handler 候选 DLL 派发测试通过，0.36 秒，验证混合载荷和缺参拒绝。

2026-12-11 · 最终固定候选验证。AutoLang `8023082a2464d2a2046cb6997c70d2f2048fb2ba`、AutoUI `06567f765a73ea06918a16fb5e37a409d8d055a2`、AutoOS `1945bd6eb39ec9f660ea7be2990e4b33753d636b`。使用在位的 28 个 app pin 和同组依赖，构建三个 debug 工具并盖章。auto、auto-ui-tool、ui-desktop 分别构建 50.838、66.993、54.101 秒，SHA-256 核验及 V-NEG/B-A01 5/5。定向复测末尾发现三个工作树被移除，导致该轮提交回读失败。按原提交恢复工作树后重新进行最后一轮全量，28 个应用都有终态，输入回读 `verified`。

- **AC-02**：Video Player、Photo Gallery 均发布首帧。Calendar、Chat、Database、AutoGet 越过原前端诊断，当前失败位于应用后端。Jade Edit 生成带控制台宿主导入的 53.9 MB Rust，并进入冷编译；宽派发 DLL 探针通过。Weather、Charts、RealWorld 越过原具名记录或 seed 诊断并达到后端。File Manager 生成 79.8 MB Rust，冷启动到达 240 秒上限。
- **AC-03**：AutoMusk、Paint、Sys Monitor 发布首帧。Jade Garden 首个诊断为 `back::api` 中 `List<Str>` 的 HOF 元素域，Tetris 首个诊断为 `back::db` 对 `str` 的下标。宿主定向测试覆盖所补 JSON、HTTP、文件、环境和长任务续跑。
- **AC-04 未达标**：按 PLAN-095 的原 2 秒首帧窗口和 240 秒启动上限，全量 1077.309 秒，9/28。对照 PLAN-1326 原始全量 6/28，新增 Calculator、Paint、Syslog、AutoMusk，Minesweeper 全量零帧。同候选单独冷跑 Minesweeper 时，原窗口发布 19 帧，耗时 3.927 秒，15 秒窗口亦通过。剩余还有 12 个 AV 后端诊断、3 个前端源码诊断，以及 Launcher、Jade Edit、File Manager 三个冷启动超时。AutoOS PLAN-096 和 AutoLang PLAN-1328 均仍是 `drafting`。AutoOS 启动债务已更新。
- 在 `C:/Users/zhaop/.codex/worktrees/lang-1327/auto-os` 中运行 `python -B D:/autostack/plan-artifacts/plan-1327/run-audit.py --candidate-name candidate-http-repair --output-dir D:/autostack/plan-artifacts/plan-1327/audit-28-final-replay` 复跑。候选盖章、输入 pin、逐应用 stdout/stderr 和校验结果均在材料目录；汇总为 `audit-28-final.md`，原始数据为 `audit-28-final/report.json`。

### 定向测试与剩余验收

测试绑定上述候选提交。明确需要编译生成 Rust 的测试在单独的构建验证环节运行。未采集的阶段耗时记为未计。

| 实际范围 | 执行结果 | 准备秒 | 发现 | 测试秒 | 清理 | 总墙钟 |
|---|---|---:|---|---:|---|---|
| `ace-a2x-rust --lib` | 日常 10 通过，显式编译 2 通过 | 9.814 | 未计 | 0.07 + 0.31 + 0.51 | 含于测试 | 未计 |
| `plan1074_event_module` | 日常 7 通过，显式构建 4 通过 | 4.78 | 未计 | 0.28 + 2.38 | 含于测试 | 未计 |
| `ace-core --lib`，`source::` 与 `json` 筛选 | 151 通过，33 排除 | 52.035 | 未计 | 4.57 | 未计 | 未计 |
| `ace-av-core --lib`，`legacy_json_text_budget_and_missing_values` | 1 通过，132 排除 | 19.158 | 未计 | 0.00（libtest 显示） | 含于测试 | 未计 |
| `plan1217_recursive_records`，显式构建 | 3 通过 | 3.904 | 未计 | 1.38 | 含于测试 | 5.573 |
| `ace-av --lib`，`age_package::live_session::tests` | 21 通过，47 排除 | 110.157 | 未计 | 1.48 | 未计 | 未计 |
| `auto-ui-runtime --lib`，`ui::ace_a2r_guest::tests` | 日常 4 通过，显式构建 5 通过 | 104.303 | 未计 | 0.09 + 2.16 | 含于测试 | 未计 |
| `auto-ui-runtime`，`av_backend` | 2 个新增用例均通过，整组 5 通过、1 个基线已有失败 | 未计 | 未计 | 2.33 / 4.97 | 含于测试 | 未计 |
| `test_v_neg_and_ba01.py` | 5 通过 | 已复用盖章候选 | 未计 | 未计 | 未计 | 未计 |
| 28 个 active ACE 应用冷跑 | 9 通过、19 未通过 | 已复用盖章候选 | 未计 | 1077.309 | 含于审计 | 1077.309 |

新增 `record_seed_and_pack_emit_checked_layout` 在 0.28 秒的日常范围内通过，`record_seed_and_pack_round_trip` 最终单例 0.88 秒，`wide_handler_frame_dispatches_mixed_payload` 单例 0.36 秒。后端的 `checked_backend_legacy_http_keeps_status_and_body` 和 `checked_backend_supports_legacy_json_file_and_env_operations` 两例串行合计 2.33 秒。其余新增 JSON 单例的 libtest 时间见表。所有新增用例均在 10 秒内。`COLL_TRAPS_FROZEN` 保持原值。AV 后端整组的遗留失败为 017-chat demo 的 `pub` 源码准入，前序 PLAN-1323 库同诊断、同 span。

`stage: work`，revision 1，状态保持 `executing`。T-01 到 T-03 已有提交及应用或定向复测证据。T-04 的完整固定回归组待跑，T-05 的 28 应用审计已留档，AC-04、复审和合入尚未完成。准备统一回归时检测到 AutoUI PLAN-175 的 AutoLang `cargo-nextest` 仍在执行，PID 27408；本轮执行了上表的单包定向验证。代码保存在 `codex/lang-1327-a2r-codegen` 和 `codex/ui-for-lang-1327`。

2026-12-11 · stage new，revision 2，outcome pass，next work。用户明确授权跑完固定回归，复审通过后合并，剩余源码与冷编译分别移交 PLAN-096、PLAN-1328。三项实现与历史审计证据保留；完整固定组尚未执行。经核对，本轮无独立指派的终审者，复审将另起一轮核对冻结代码、完整回归与规范增量。

2026-12-11 · 等待机上固定回归时同步已落地的 PLAN-175。AutoLang 实现和规范候选 `b19d924d217892dcdbe4ffbc4c8f81e1962352fc` 与 AutoUI 候选 `4797803c1b1130dff9b2eead7dc62ff141fcd4fe` 均经 range-diff 核对，六个和五个原补丁逐一等价。主线的 AGE 会话和 AV 变化使旧 28 应用审计保留为历史对照。原候选的缺口已交接给 AutoOS PLAN-096 和 AutoLang PLAN-1328。

宽事件测试改用临时目录，消除了对计划归档后会清理的材料路径的依赖。在本轮候选上重新显式准备 AutoUI libtest 用时 376.669 秒。宽事件单项通过，测试 0.52 秒，含启动与收尾 1.479 秒。完整 guest 范围日常 4/4（0.07 秒）、构建验证 5/5（1.88 秒），两次执行合计墙钟 2.391 秒。AutoLang 四个固定组仍等待其他机器任务释放；排队和选择见材料目录的 review-fixed-occupancy.log 与 final-group-selection/selection.json。

2026-12-11 · 固定组首轮，候选 AutoLang `870f11e619269fb25b72bc0c23311951995b44e2`，AutoUI `4797803c1b1130dff9b2eead7dc62ff141fcd4fe`。四组 debug 准备 791.744 秒，分组执行总墙钟 1988.699 秒，原始门禁退出 1。保留原条件、配置哈希、归档与测试结果。

| 固定组 | 通过 | 失败 | 未终态 | 发现秒 | 执行秒 |
|---|---:|---:|---:|---:|---:|
| ace-source | 1359 | 3 | 0 | 3.098 | 18.427 |
| ace-av | 2036 | 22 | 429 | 见原收据 | 1800.020 |
| ace-a2x | 673 | 0 | 0 | 见原收据 | 130.359 |
| ace-rust-lowering | 0 | 4 | 0 | 见原收据 | 2.524 |

三项源码失败及 22 项 AV 失败均找到相同的主线历史用例和首条诊断。AV 组到达 1800 秒组时限，余项从同一准备收据补跑。额外准备 SQLite 原生 provider 后补跑其三项失败。初次补跑未启用 nextest 的 JSON 日志开关，测试体未启动；已修正并保留独立重跑收据。Rust lowering 四项均在打开夹具时失败，`tests/conformance/build.rs` 仍按 PLAN-1277 迁移前的层级计算根目录。先回放冻结 AV 用例，再修正路径并核验四项原断言。当前 T-04 保持待完成。

AutoUI `av_backend` 在新基线上显式准备 85.086 秒。新增 HTTP 续跑用例 2.27 秒通过，JSON、文件及环境用例 0.06 秒通过。全文件 5 通过，既有 Chat demo 仍因 `pub` 源文件准入失败，原诊断 span 323..326，耗时 3.73 秒。

## 9. 待澄清事项

- `sys.*`（`025-sys-monitor`）与 `auto.env`（`036-tetris`）在 `auto-ui` `av_backend` 是否已有部分托管实现或需同步开端接能力，T-03 开工前先只读核对 `auto-ui` 与 `ace-av-core`。

### r2 固定回归复审

2026-12-11 · `stage: review | plan_revision: 2 | outcome: blocked | status: executing`。本轮冻结 AutoLang `407efe3fc005467b5cc9326f6a680fc31be626b7` 和 AutoUI `4797803c1b1130dff9b2eead7dc62ff141fcd4fe`。四个固定组共选择 4,526 项，4,499 通过、27 失败、0 未终态。AC-01 阻断，T-04 保持打开。同步 PLAN-175 后的盖章候选已复验 28 个相同 app pin，首帧 10/28，SHA-256、V-NEG/B-A01 5/5 和输入回读均通过。AC-04 的审计证据已齐。T-05 的合并项等待 AC-01 通过。[复审记录](../../reviews/1327-a2r-codegen-record-pack-and-av-backend-builtins-review.md)

2026-12-11 · `stage: review | plan_revision: 2 | outcome: blocked | status: executing`。当前 AutoLang 主线 `4d6c8e54bc9915b3b6aacb402a1fbe3980c7b2d3` 用同一 Windows debug 配置复现 SQLite `__chkstk` 和两个 A2R `E0277`。同名用例与候选首个实际错误一致，三项均为基线失败。原固定组仍为 4,499 通过、27 失败，AC-01 阻断合并。[主线复验与复审记录](../../reviews/1327-a2r-codegen-record-pack-and-av-backend-builtins-review.md#当前主线三项失败复验)

2026-12-11 · `stage: work | plan_revision: 2 | outcome: pass`。修复本计划引入的 AC-03 后端接收者误改写。AutoUI 候选 `b1841091d24e216498286a0d5ad3e0c2d9b9e2d8` 让 HTTP 和文件兼容操作经普通包模块绑定，保留已有模块、导入别名与局部接收者。三个原失败用例恢复基线结果，旧式 HTTP／JSON／文件／环境对照通过。`stage: review | outcome: blocked`，复核本次修复通过，AC-01 完整固定组门禁仍失败。[回归修复复核](../../reviews/1327-a2r-codegen-record-pack-and-av-backend-builtins-review.md#后端接收者回归修复复核)

2026-12-11 · `stage: new | plan_revision: 3 | outcome: pass | next: work`。用户授权 Phase 4 和 AC-01 修订，复跑及复审通过后合并。原四组、27 项失败、AutoUI `b1841091` 的接收者修复与 28 应用历史证据保留。继续使用两仓原权威工作树，同步当期主线并重新取证。

2026-12-11 · `stage: work | plan_revision: 3 | status: executing`。第一轮定向复验共 166 项，163 通过、3 失败，原 20 项功能失败关闭证据为 17 项。两项宽标量集合均通过六后端验证。余下三项 AGE 图形失败已补齐无宿主执行的聚合 lowering 和资源构造器准入，等待复验。新候选 `c437771c8a` 以合入 PLAN-1334 的主线 `e2662b4fe3` 为基线。对照检出 `25fb4dbd68` 在该主线上仅叠加同一 nextest 调度配置。七个原计时用例独占测试线程池，输入、断言和预算沿用原测试。保留第一轮收据和原始 27 项失败，AC-01、AC-05 和合并门禁待完整复跑。[定向复验收据](../../../../plan-artifacts/plan-1327/phase4-targeted-r3a.md)

2026-12-11 · `stage: work | plan_revision: 3 | status: executing`。候选 `aee8031cd5` 的 AGE 图形定向复验 12/12 通过，Windows debug 准备 64.754 秒，执行及退出 1.380 秒。原功能失败中余下三项在本轮通过。七项计时用例及完整固定组对照仍待执行。基线验证副本和两边临时目录放在 D 盘，保留同一固定组及调度配置。[图形复验与基线说明](../../../../plan-artifacts/plan-1327/phase4-targeted-r3c.md)

### r3 Phase 4 · Wave 2 集成复跑

2026-12-11 · `stage: work | plan_revision: 3 | status: executing`。合入 PLAN-178 后的第一轮六组联合执行保留 [原始收据](../../../../plan-artifacts/plan-1327/phase4-fixed-candidate-wave2/full/results.json)。AV 已通过 2,428 项，组时限到达时 64 项未终态。原七项计时用例全部在原预算内通过。A2X 的 Wave 2 负控发现普通入口误接宽场景事件，Native 另有一项闭包指纹断言待同配置基线复验。

源码修复提交 `207d6b29e6` 保留普通宽 handler，并将专用宽场景事件约束到 Wave 2 准入。候选 `b2919114d1` 的 Wave 2 用例、记录布局和记录 seed 实编译读回 3/3 通过，AV 定向检查 6/6 通过。正式联合复跑用同一配置对照主线 `ce63852581` 和候选，基线检出 `71e1762e17` 只叠加同一 nextest 配置。当前状态仍为 executing。原 27 项、补跑和排除记录全部保留。[复跑命令](../../../../plan-artifacts/plan-1327/phase4-replay.md) · [原始失败收据归档](../../../../plan-artifacts/plan-1327/phase4-original-fixed-receipts.zip) · [定向复验收据](../../../../plan-artifacts/plan-1327/phase4-wave2-abi-repair/results.json)

### r3 Phase 4 最终复审

2026-12-11 · `stage: work | plan_revision: 3 | status: execution_done`。AutoMusk 同 pin 回归已修复。具名和位置参数记录构造共享既有 AGE `.to_int()` 整数上下文转换，Option 用例继续通过。修复后的完整六组对照与合入前 043 刷新均通过，原 27 项关闭。冻结合并候选为 AutoLang `f2a5098808`，AutoUI `c00f6a61ed`。

2026-12-11 · `stage: review | plan_revision: 3 | outcome: pass | status: reviewed`。AC-01 至 AC-05 的实际结果、原始失败、首帧波动和后续责任见[复审记录](../../reviews/1327-a2r-codegen-record-pack-and-av-backend-builtins-review.md#r3-phase-4-最终复审)。[复跑证据](../reports/1327-replay.md) 已随计划校验并保存。T-05 的合入与归档在验收之后执行。

2026-12-11 · `stage: merge | plan_revision: 3 | outcome: pass | status: archived`。复审提交 `c4fafbd386` 已绑定冻结实现和证据。AutoUI 已快进到 `c00f6a61edde6869597aad716858ab49c65207d3`。AutoLang 纳入复审文档后以 range-diff 核对 20 个提交等价，已快进到 `8a567333edf4a78fe991cef8f2fbb8ea1223af16`，实现和规范与测试提交 `f2a5098808` 的对应文件一致。T-01 至 T-10 完成。[交付报告](../reports/1327-delivery.md) · [复跑入口](../reports/1327-replay.md)

2026-12-11 · `stage: merge | checkpoint: cleaned`。已按 Git Bash 和 PowerShell 守卫移除 8 个专用工作树、26 个嵌套应用工作树和两条已合入分支。AutoOS 主检出复核 28 个应用清单条目，缺失 `pac.at` 为 0。原始 27 项收据和可复跑输入按具名保留 `ACE-A2R-1327-096-1328-REPLAY` 留档，供 PLAN-096 和 PLAN-1328 接续。[复跑入口](../reports/1327-replay.md)
