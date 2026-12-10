---
plan_id: PLAN-1327
status: executing               # drafting → executing → execution_done → reviewed → archived
feature_name: a2r-codegen-record-pack-and-av-backend-builtins
author: []
created_at: 2026-12-10
updated_at: 2026-12-10
plan_revision: 1
depends_on:
  - archive/1321-ace-a2r-widget-http
  - archive/1322-a2r-dynamic-list-recovery
  - archive/1326-a2r-desktop-dyn-display

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: []
touched_goals: []             # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: [a2x-rust, ace-core, ace-av-core]
current_step: 0
total_steps: 5
---

# [PLAN-1327] a2r-codegen-record-pack-and-av-backend-builtins

## 0. 变更摘要

2026-12-10 r1。以当前 `auto-lang` 主干基线（本地已完成 `0dd7f876` `auto.http.*` 准入与降阶、`3672c3a4` `Dyn -> List`/数值恢复、`2e94fabd` `A2xDyn`/`A2xList` 所有权借用 + `a2x_str_display_dyn` + 裸 `[]` 模型字段推断扩展，28 应用 A2R 通过率已由 4/28 推至 5/28）为起点，集中收口三批共用编译器与后端原语能力：① A2R 前端剩余 `rustc` 代码生成缺陷、widget intrinsic 与 `use-after-move`；② 具名 `record -> A2xDyn` 打包与 `seed` record payload；③ `ACE/AV` 进程内后端缺失宿主原语（同时服务 AV 与 A2R 双轨）。

## 1. 目标

在语言与编译器仓 `auto-lang` 内按三阶段消除当前 28 应用 A2R 审计及 [AutoUI PLAN-180](../../../auto-ui/docs/plans/180-av-71-gallery-and-dual-lane-reverification.md)（71/71 AV 画廊）暴露的共享语言/运行时阻断，使 28 个 active ACE 应用中除纯体量性能项（`028-launcher`，见 [PLAN-1328](1328-a2r-module-size-and-compile-time.md)）和 App 自身源码项（见 [AutoOS PLAN-096](../../../auto-os/docs/plans/096-os-apps-source-cleanup-and-config-backend.md)）外全部通过 A2R 编译与首帧验收。

## 2. 架构方案

- **Phase 1（`crates/a2x-rust` 局部代码生成收口）**：修复残余 Rust 类型/生命周期错配（`E0308`/`E0596`/`E0106`）、补齐未路由的 `auto.widget.*` 内建并修正最后 1 处 `use-after-move`。
- **Phase 2（`crates/a2x-rust` 具名 `record` 动态互操作）**：在 `pack_to_dyn` 与 `a2r.module.payload` 为具名 `record` 合成字段级 `A2xDyn::Object` 打包助手及 seed 载体，守住 `COLL_TRAPS_FROZEN` 冻结契约与嵌套引用边界。
- **Phase 3（`crates/core` + `crates/av-core` ACE/AV 后端原语对齐）**：为进程内受检后端 `back/api.at` 补齐缺失宿主原语（`json.*`、`http`、`fs.write`、`sys.*`、`auto.env`），与 [AutoUI `av_backend`](../../../auto-ui/crates/auto-ui-runtime/src/ui/) 调度对齐。

## 3. 需求分析与背景调查

- **并发边界与去重约定**：
  - [PLAN-1326](archive/1326-a2r-desktop-dyn-display.md)（`archived`）已交付动态值 `TextDisplay`；本计划在 `030-video-player`/`029-photo-gallery` 动工前先核对 `PLAN-1326` 合入状态，避免在 `lower_coll.rs` 同一函数重复编辑。
  - [PLAN-1323](archive/1323-a2r-editor-host-and-a2py-catalog.md)（`archived`）已交付编辑器宿主，实机探针同时覆盖 `auto.widget.console.clear.v1`。本计划按原验收合同核对应用的控制台和时钟调用，开始修改前先核对现有接线。
  - 本仓本地基线 `0dd7f876`/`3672c3a4`/`2e94fabd` 已落地 [PLAN-1321](archive/1321-ace-a2r-widget-http.md) 与 [PLAN-1322](archive/1322-a2r-dynamic-list-recovery.md) 的核心 A2R 能力，本计划不重复造轮子。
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

## 5. 测试设计

- **单元测试（`auto-lang`）**：`cargo test --offline -p ace-a2x-rust`（含 `rustc --emit=metadata` 编译验证新增用例与 `collections_and_language_runtime_sources_both_compile_with_rustc`）、`cargo test --offline -p ace-core --lib`、`cargo test --offline -p ace-av`。
- **宿主集成测试（`auto-ui`）**：`cargo test --offline -p auto-ui-runtime --features ace-bridge --lib ui::ace_a2r_guest` 与 `av_backend`。
- **端到端基线门（`auto-os`）**：重编并盖章 `auto-os/.auto/ace-candidate/`（`auto-ui-tool.exe` + `ui-desktop.exe --features ace-min`），运行 `python scripts/tests/test_v_neg_and_ba01.py`（5/5）与 28 应用 A2R 审计脚本。

## 6. 验收标准

- **AC-01**：`ace-a2x-rust`、`ace-core`、`ace-av` 与 `ui::ace_a2r_guest` 全部定向单测通过且零回归；`COLL_TRAPS_FROZEN` 未被修改。
- **AC-02**：Phase 1 目标（`030`、`029`、`026`、`auto-get`、`jade-edit`、`017`、`016`）全部跨过当前前端阻断；Phase 2 目标（`014`、`027`、`024`、`023`）全部跨过 `record` 打包/`seed` 阻断。
- **AC-03**：Phase 3 目标（`auto-musk`、`jade-garden`、`031-paint`、`025-sys-monitor`、`036-tetris`）跨过 `back/api.at` 原语阻断。
- **AC-04**：配合 [AutoOS PLAN-096](../../../auto-os/docs/plans/096-os-apps-source-cleanup-and-config-backend.md) 落地后，28 应用 A2R 审计目标除 `028-launcher` 性能项（见 [PLAN-1328](1328-a2r-module-size-and-compile-time.md)）外达到全通（27/28+），交接至 [AutoUI PLAN-180](../../../auto-ui/docs/plans/180-av-71-gallery-and-dual-lane-reverification.md) 与 [PLAN-1324](1324-m2-windows-app-acceptance.md)。

## 7. 执行步骤

- [ ] **T-01**（Phase 1）修复 `a2x-rust` 剩余 4 个 `rustc` 错（`E0308`/`E0596`/`E0106`）、接入 `console.clear`/`time.now-ms` intrinsic 并修复 `016-calendar` `use-after-move`。
- [ ] **T-02**（Phase 2）实现具名 `record -> A2xDyn` 打包合成与 `seed` record 字段支持，并补齐单测。
- [ ] **T-03**（Phase 3）在 `ace-core` / `ace-av-core` 补齐 `json.*` + 后端 `http`、`fs.write`、`sys.*`、`auto.env` 受检后端原语（先做并发边界核查后再改共享表）。
- [ ] **T-04** 运行 `ace-a2x-rust`、`ace-core`、`ace-av` 与 `auto-ui-runtime` 相关测试（禁止非必要跑 `cargo t`/`docs_gen`）。
- [ ] **T-05** 重建并盖章 `auto-os/.auto/ace-candidate/`，验证 `test_v_neg_and_ba01.py`（5/5）并执行 28 应用 A2R 审计对照，复审后归档。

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

## 9. 待澄清事项

- `sys.*`（`025-sys-monitor`）与 `auto.env`（`036-tetris`）在 `auto-ui` `av_backend` 是否已有部分托管实现或需同步开端接能力，T-03 开工前先只读核对 `auto-ui` 与 `ace-av-core`。
