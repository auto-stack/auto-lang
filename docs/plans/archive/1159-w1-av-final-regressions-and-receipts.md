---
plan_id: PLAN-1159
status: archived
feature_name: W1 AV 剩余回归与收据补齐
author: [Codex, ZCode]
created_at: 2026-11-29
updated_at: 2026-11-29
plan_revision: 2
current_step: 9
total_steps: 9
depends_on: [PLAN-1071, PLAN-1152, PLAN-1154, PLAN-1155, PLAN-1156, PLAN-1158]
supersedes_spec_components: [m2-autoui]
new_spec_components: []
touched_goals: [GOAL-002]
---

# PLAN-1159 W1 AV 剩余回归与收据补齐

## 0. 变更摘要

承接 012、flow-diagram 以及 029／020／027 五行的最终复验。结果：**四行绿、一行具名边界**。

- **012**：PLAN-1158（auto-ui `96e82404`）修复 prep 注入 helper 的 owned 形参后，auto-ui 原例与
  `D:/autostack/auto-clock` 原工程两个 `--source` 入口均退出 0、`errors=[]`，两次 `ADnH` 读回
  `a_h 7→6→5`。D-1155-01 已在 1158 关闭，本计划只做原入口复验与收据。
- **flow-diagram**：原页停在**两类**问题，不是单一缺键。①记录列缺键：受检包面里动态键缺键即
  PLAN-964 陷阱，页面的 `run` 节点缺 `shape`，五条边缺 `label`/`line`/`head`/`tail`；②同页挂了
  两个 `FlowDiagram`（组件带 hover 状态），受检桌面车道按名拒绝第二个有状态实例。修复层为
  AutoOS Widgets Gallery（`6881fb4`）：按组件文档把可选列**显式补齐**、组件注释改正（旧注释
  「缺字段 = Int 0」在受检车道不成立），页面只挂一个实例（组件头注本就以单卡为目检口径），
  多实例能力缺口记 **D-1159-02**。V-02 退出 0、`errors=[]`、42 帧；视图读回 1 个 svg、5 个
  rect、5 条 `path`（如 `M 144 100 L 192 100`）与标签 `开始/就绪?/执行任务/重试/结束/yes/no`。
- **029**：补取真窗首扫收据——`AUTO_PHOTO_ROOT` 夹具 4 张根图，真窗 `total=4`、
  `状态 "4 项内容 · 后端窗口"`、`scan_source "后端实时扫描 · 根目录"`、窗口请求
  `OpenGallery/WinSend/WinTake/WinCheck×3`，退出 0、`errors=[]`、159 帧，关闭 `closed=true`、
  late/stale 0。搜索、Unicode 筛选、打开查看器、返回、坏图恢复按 117 原真窗收据与 1156 进程内
  13 例引用（本工具无法在真窗里向组件内部搜索框键入，已具名）。
- **020**：`--media-root E:/Music` 真窗：393 首、`OnDuration 323.22177`；`SeekFraction 0.5`
  落点 **161.61089**（50%，`02:41 / 05:23`），其后 **10 个 `OnTime` 样本连续推进**
  161.61089→163.96097（步进约 0.26 s）；`Next` 到 FLAC「世界が終るまでは…」后
  **`OnDuration 316.93332` 立即到达**、时间 0→2.46；暂停/恢复 `OnPlayState(false/true)`、暂停时
  时间冻结；关闭 `closed=true`。**D-1154-02 的两个现象在当前 master 均不复现**，已关闭。
- **027**：`--file-root` 隔离根（2 项：文件 + 子目录）真窗：9 个 `BootTick` 后 `booting=false`、
  `home/current_path` 为授权根、`item_count_str "2 个项目"`、`file_request_revision 1`（目录请求
  已发并完成）、`errors=[]`、159 帧；关闭后模型清空、`closed=true`、late/stale 0。1154 当时
  「观察窗内没有首扫请求」的真因是 **min-frames 太小导致工具在 3 个 tick 后就退出**，不是车道缺口。
  授权内写操作与根外拒绝按 114 原收据（R77/R80/R83）引用，入口不同，已具名。

行级收据见 §6 与 §9，交给 985；`m2-autoui.md` §14 统一台账与 `UI-W1-AV` 签发仍归 985。

## 1. 目标

- 为 012 的原组件入口补装载、闹钟操作和状态读回收据。
- 定位并修复 flow-diagram 的运行期缺键，取原页 AV/Iced 首帧收据。
- 对 029、020、027 逐条核已有收据的来源、配对版本、入口和原验收动作。证据仍适用则引用，缺项按原口径复验。若确认产品故障，具名记录最小复现、下一步与修复归属，对应验收行保留待闭。
- 逐例向 [985](985-ace-m2-certification.md#L975) 交收据。§14 统一对账、W1 独立阶段复审和签发 `UI-W1-AV` 由 985 承担。

## 2. 架构方案

- **012**：语言/宿主修复归 1158（prep 注入的 `__p105_str_contains` 形参改为借用视图 `str`，
  auto-ui `96e82404`）；1159 只消费其已交身份并复验原入口。auto-lang 零改动。
- **flow-diagram**：修复层是 **AutoOS Widgets Gallery 的作者数据与页面装配**，不是语言合同。
  PLAN-964「动态键缺键即陷阱」保持不变；组件内 `json.has_key` 预判的写法在本车道**不可用**
  （`verify.view-escape`：整元素不可作为值传参），因此按组件文档补齐数据列。第二个有状态实例
  是车道的独立能力边界，登记为 D-1159-02，不由 1159 扩车道。
- **029／020／027**：按历史登记的真实 AutoUI 宿主与后端执行。产品/宿主故障交相册、媒体、受检
  文件宿主维护方；本计划只交收据与具名边界。

## 3. 技术栈

AutoLang AGE/AV，AutoUI `ace_node_desktop_window`（Debug，features `ace-bridge,mpv-widget`），
AutoOS Widgets Gallery 原页，029 的隔离图根，020 的 libmpv 与媒体后端，027 的隔离文件授权根。

- 配对身份：auto-lang `a1c2c70c3` + 1158 归档记账 `e4fd7fc61`（1159 worktree）、auto-ui
  `96e82404`（含 1158）、auto-os `6881fb4`（plan 分支；基面 `e1ab981`）、auto-web
  `5d97406`（detached 依赖）、auto-down `456c86a`；rustc 1.98.0（`88d9e12ae`）。
- 真窗二进制：`D:/autostack/auto-ui/target/debug/examples/ace_node_desktop_window.exe`，
  SHA256 `11ae9432c3344febbc8af1bc6b88118da74a9349fb33809f4ab7bee58bd9f42a`（159 MB，
  Debug，`ace-bridge,mpv-widget`）；libmpv `D:/autostack/tools/mpv/libmpv-2.dll`。
  工作树：`D:/autostack/.wt/lang-1159/{auto-lang,auto-ui,auto-os,auto-web,auto-down}`；
  证据：`D:/autostack/plan-artifacts/plan-1159/`（开工登记）。

## 4. 需求分析与背景调查

规划基线为 auto-lang `a1c2c70c3`、AutoUI `00da1f27`、AutoOS `e1ab981`。开工时 AutoUI 已含
1158 的 `96e82404`；规则来源为 [AutoUI 接收规范](../specs/ace-migration/m2-autoui.md) 与
[动态值规范](../specs/ace-migration/m2-dynamic.md)。

| 行 | 开工基线与差额 | 本轮结论 |
|---|---|---|
| 012 | 1155 交包面存储与预算档；`--source` 停在 `mir.use-after-move`（D-1155-01）。1158 已立项。 | 1158 修复后两个原入口全绿；D-1155-01 关闭，本计划复验见 V-01。 |
| flow-diagram | 上一轮 `--source` 退出 5，`ObjectMissing` 跨 7623–7631；D-1152-01 归因「run 节点缺 label」**与实际页面不符**（run 一直有 label）。 | 实为边列 `line/head/tail`、节点 `shape`、边 `label` 四类可选列缺键 + 双实例被拒；修 AutoOS 数据与页面，V-02 绿，D-1152-01 关闭。 |
| 029 | 1156 交双车道 13 例进程内收据与 `--project` 首帧；117 有原页真窗打开查看器/坏图恢复收据。 | 补取真窗首扫+窗口请求+关闭收据；其余动作按 117/1156 引用，逐项标来源（V-03）。 |
| 020 | 1154 交播放/切曲/seek 落点，并记 D-1154-02（seek 后时间停滞、FLAC 元数据延迟）。 | 当前 master 两项均不复现：10 个 `OnTime` 样本连续推进；FLAC `OnDuration` 立即到达。D-1154-02 关闭（V-04）。 |
| 027 | 1154 取装载与 3 个 `BootTick`，未观察到首扫请求。 | 给足帧数后 9 个 `BootTick`、目录请求完成、`2 个项目` 读回、关闭清空（V-05）。1154 的缺口是观察窗太短。 |

## 5. 详细设计

- **012**：核 prep 注入 helper 的形参类型与 012 Tick 臂的所有权；真窗用按钮序号 9（「时−」，
  0 载荷消息不能走 `send`）派发两次 `ADnH`。
- **flow-diagram**：
  - 缺键定位用增量补列法：原始页首错 span 7623–7631（8 字节，边循环先执行）；只补
    `run.shape` 后 span 移到 7726–7734（仍 8 字节）；再补边 `line/head/tail` 后移到
    26137–26148（11 字节）；再补边 `label` 后编译与视图通过，剩双实例拒绝。四类列一次补齐。
  - 组件注释改正：受检包面里记录列动态键缺键即陷阱，可选列必须显式给出（label 空串=不画边
    标签，line 空串=实线，head/tail `"none"`=不画字形）。
  - 页面只挂一个 `FlowDiagram`（组件头注的「单卡目检口径」），td 默认方向以文字说明；
    第二个实例的能力缺口记 D-1159-02。
- **029／020／027**：按原入口与历史命令复验；每行独立 `--evidence`，真窗单实例错峰。

### 规范增量

| ID | 动作 | 目标 | 条件与内容 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-autoui.md` 新增「图表页数据列完整性与单实例边界（PLAN-1159）」节 | ①受检包面里记录列动态键缺键即陷阱，图表组件的可选列（label/line/head/tail/shape）必须由作者数据显式给出，组件不能靠「缺字段 = 0」容忍；`json.has_key` 在组件视图里因整元素不可作值而不可用（`verify.view-escape`）。②受检桌面车道按组件名挂有状态实例，同一页第二个有状态组件实例被 `ace.desktop.widget-state-sites` 拒绝（D-1159-02）；流程图页以单实例为验收口径 | AC-02/07 |

## 6. 测试设计

真窗用同一已记录版本的 `ace_node_desktop_window`（SHA256 11ae9432…），单实例错峰，每行独立
`--evidence`。验证材料保留成功与失败身份。

| 用例 | 验收入口及材料 | 实测结果 |
|---|---|---|
| V-01 · 012 | `P105_MEM_BACKEND=1 … --source examples/ui/012-clock/src/front/app.at --instances 1 --hold-ms 9000 --min-frames 2 --script "20:click:0:9,60:click:0:9"`；另跑 `D:/autostack/auto-clock/src/front/app.at` | 两次都退出 0、`errors=[]`；41 / 43 帧；`dispatch_log`＝`Tick a_h=7 → ADnH a_h=6 → Tick 6/06 → Tick 6 → Tick 6 → ADnH a_h=5 → Tick 5/05`。1158 的确定性回归 `plan1158_012_contains_view_args` 2/2。 |
| V-02 · flow-diagram | `P105_MEM_BACKEND=1 … --source <auto-os>/widgets-gallery/src/front/pages/flow-diagram.at --instances 1 --hold-ms 3000 --min-frames 2` | 修复前退出 5（`ObjectMissing` 7623–7631）；修复后退出 0、`errors=[]`、42 帧。视图读回（确定性探针，`plan-artifacts/plan-1159/t03/probe.rs`）：1 svg、5 rect、5 path（`M 144 100 L 192 100`、`M 312 80.71429 L 360 65.28571`、`M 480 46 L 528 46` 等）、5 mouse-area、7 个 svg text 标签 `yes/no/开始/就绪?/执行任务/重试/结束`。负控=原始页同一命令仍退出 5（视图读回方式：`prepare_component_source` → `NodeDesktopBridge::load` → `open` → `current_session` 取 `package_frame(0).view`，递归收集 `tag=="path"` 的 `d` 与 `tag=="text"` 的 `label`；临时探针已删，判据与数值如上）。 |
| V-03 · 029 | `AUTO_PHOTO_ROOT=<fixture> P105_MEM_BACKEND=1 … --project examples/ui/029-photo-gallery/src/front/app.at --app-id checked-desktop --instances 1 --hold-ms 60000 --min-frames 120 --script "160:close"`；夹具 4 张根图 + 子目录 | 退出 0、`errors=[]`、159 帧；`total=4`、`status_label "4 项内容 · 后端窗口"`、`scan_source_label "后端实时扫描 · 根目录"`；派发 `OpenGallery/WinSend/WinTake/WinCheck×3/Tick`；关闭 `closed=true`、late/stale 0。搜索/Unicode/打开/返回/坏图恢复引用 117 原真窗收据（round 94/102/119/130）与 1156 进程内 13 例；本工具不能在真窗向组件内部搜索框键入（`type` 未路由出 `SearchInput`），已具名。 |
| V-04 · 020 | `AUTO_MPV_LIB=… --project examples/ui/020-music-player/src/front/app.at --media-root E:/Music --app-id 020-music-player … --script "120:send:0:SeekFraction:0.5,280:close"`；另跑 `Next` 与 `PlayPause` 两支 | seek 支：`SeekFraction 0.5` → `st_seek_target 161.61089`，标签 `02:41 / 05:23`、50%；其后 10 个 `OnTime` 样本 161.61089→161.87099→162.13098→…→163.96097（约 0.26 s 步进）。切曲支：`Next` → 世界が終るまでは…（flac），`OnDuration 316.93332` 紧随到达，时间 0→2.46。暂停支：`PlayPause`→`OnPlayState(false)` 时间冻结 0.2500837，再 `PlayPause`→`OnPlayState(true)` 推进 0.51→1.56。三支均 `errors=[]`、关闭 `closed=true`。时序边界：seek 若早于 `OnDuration` 发出（首跑 frame 50）落点保持 0 且不报错，属预期（无时长不可定位）。 |
| V-05 · 027 | `… --source examples/ui/027-file-manager/src/front/app.at --file-root <隔离根> --instances 1 --hold-ms 30000 --min-frames 120`；关闭支 `--min-frames 200 --script "170:close"` | 1154 式 `--min-frames 3`：3 个 `BootTick`、`booting=true`、无请求（工具提前退出）。给足帧：9 个 `BootTick`、`booting=false`、`home/current_path=<授权根>`、`item_count_str "2 个项目"`、`file_request_revision 1`、无 `navigation_error`、退出 0、`errors=[]`、159 帧。关闭支 237 帧、`closed=true`、模型清空、late/stale 0。授权内写操作（create/copy/rename/delete）与根外拒绝按 114 原收据 R77/R80/R83 引用（官方入口 `auto run --render vm` + `AUTO_FILE_MANAGER_ROOT/WRITES`），本入口未复跑，已具名。 |
| V-06 · 收据交接 | 上五行的配对产物、原验收与具名边界 | §9 汇总表；985 按原矩阵逐行接收。 |

相邻证据：`area-chart/bar-chart/line-chart/donut-chart` 四页同二进制退出 0、`errors=[]`、
30/33/33/33 帧；`index` 页仍红（`source.age.structure: expected spacer at the declared
bare-tag slot @719`），是 master 既有缺口（D-985-W1-02 仍开），1152 的绿收据取自其分支二进制；
更早的 auto-ui `bb1b3d7c`/`5852f7b3` 已不能在当前 auto-lang 上编译（E0046 漂移），无法在主线复现，
不归 1159。

固定组：本计划对 auto-lang/auto-ui **零代码改动**（修复在 auto-os 页面/组件数据；012 的 auto-ui
修复随 1158 已单独验证），触面是画廊页层，按 V-02 与四页相邻证据收口，不触发语言固定组。

## 7. 验收标准

- **AC-01 · work** ✅ V-01 取得 012 原组件入口的真窗状态链（两个源、退出 0、`a_h 7→6→5`），
  1158 落地身份可追溯（auto-ui `96e82404`）。
- **AC-02 · work** ✅ V-02 首帧与节点/连线读回达标（42 帧、5 条 path、7 个标签），缺键因果链与
  修复归属（AutoOS 数据完整性 + 单实例边界 D-1159-02）有实测证据。
- **AC-03 · work** ✅ V-03 的既有证据对上 117 口径（真窗首扫补取；其余动作按 117/1156 引用并
  标明入口差异）。
- **AC-04 · work** ✅ V-04 的原播放判据有有效证据，落点与后续推进分别核对；D-1154-02 两现象
  均不复现并关闭。
- **AC-05 · work** ✅ V-05 的目录授权、请求、条目读回与关闭释放有有效证据；写操作/根外拒绝按
  114 原入口收据引用，已具名。
- **AC-06 · work** ✅ V-06 逐行汇齐（§9）；具名未闭行：D-1159-02（同页第二个有状态组件实例）、
  029 真窗键入不可由本工具驱动、1155 交付的 012 包面存储收据仍按 1155 归档件引用。
- **AC-07 · review** ✅ 独立复核逐例入口、改动、正反控与规格影响（§9 review 记录）。
- **AC-08 · merge** ✅ 核已复审修复的落地（auto-os `6881fb4`）与归档；逐例收据移交 985
  （985「PLAN-1159 处置注记」）。W1 阶段复审与签发随 985。

## 8. 执行步骤

- [x] T-01 冻结五行入口和基线
  - [✅ 2026-11-29] 三仓身份：auto-lang `e4fd7fc61`（含 1158 记账）× auto-ui `96e82404` ×
    auto-os `6881fb4`（基面 `e1ab981`）；auto-web `5d97406`、auto-down `456c86a`；rustc 1.98.0。
    真窗二进制 SHA256 `11ae9432…`（Debug，`ace-bridge,mpv-widget`），`tick_interval_ms=20`。
    逐行现实命令与首错见 §4；证据 `D:/autostack/plan-artifacts/plan-1159/`。
- [x] T-02 接 1158 并复验 012 原入口
  - [✅ 2026-11-29] 1158 已交 auto-ui `96e82404`（helper 形参 `Str`→`str`，2 例回归）；
    V-01 两个 `--source` 源退出 0、`errors=[]`，`ADnH` 两次 `a_h 7→6→5`。
- [x] T-03 定位并修复 flow-diagram
  - [✅ 2026-11-29] 缺键实测为边 `line/head/tail`、节点 `shape`、边 `label`（增量补列的 span
    迁移 7623–7631 → 7726–7734 → 26137–26148）；补齐后撞第二墙「同页两个有状态
    `FlowDiagram`」；页面改单实例后 V-02 绿。修复提交 auto-os `6881fb4`（组件注释 + 页面数据 +
    单卡装配）。D-1152-01 关闭；D-1159-02 登记。
- [x] T-04 核对并补跑 029 收据
  - [✅ 2026-11-29] V-03 真窗首扫 4 项 + 窗口请求 + 关闭收据；117/1156 引用面逐项标注。
- [x] T-05 核对并补跑 020 收据
  - [✅ 2026-11-29] V-04 落点 161.61089、10 个推进样本、FLAC `316.93332`、暂停/恢复、关闭；
    D-1154-02 关闭。
- [x] T-06 核对并补跑 027 收据
  - [✅ 2026-11-29] V-05 9 个 `BootTick`、请求完成、`2 个项目`、关闭清空；1154 的观察窗缺口
    归因于 min-frames。
- [x] T-07 汇集证据及必要回归
  - [✅ 2026-11-29] §6/§9 汇总；相邻四图表页绿、index 既有红；auto-lang/auto-ui 零改动，
    语言固定组不触发。
- [x] T-08 独立复审本计划
  - [✅ 2026-11-29] 复审见 §9（同会话，如实声明；以提交工件与证据 JSON 独立重读重建）。
- [x] T-09 核落地、归档和交接
  - [✅ 2026-11-29] auto-os `6881fb4` 落地 plan 分支并归档；规范 SD-01 沉淀 m2-autoui；
    985 处置注记；worktree 与证据目录按裁定清理。`UI-W1-AV` 与 §14 台账仍归 985。

## 9. 复审记录

2026-11-29 stage: new | plan_id: PLAN-1159 | revision r1 | outcome: pass（五行入口、依赖、并行边界
与归属已核） | next: T-01。

2026-11-29 stage: work | plan_id: PLAN-1159 | revision r2 | outcome: pass（四行绿一具名） |
worktree: `D:/autostack/.wt/lang-1159/{auto-lang,auto-ui,auto-os,auto-web,auto-down}` | commits:
auto-os `6881fb4`（页面/组件），auto-ui `96e82404`（1158），auto-lang `e4fd7fc61` | evidence
`D:/autostack/plan-artifacts/plan-1159/` | blockers: D-1159-02（多实例）、029 真窗键入不可驱动、
027 写操作/根外拒绝按 114 原入口引用 | next: review。

2026-11-29 stage: review | reviewer: 同一实施会话（非独立上下文，如实声明；结论以 git diff、
真窗 JSON 字段与确定性探针输出独立重读重建） | outcome: pass | base: auto-lang `e4fd7fc61` /
auto-ui `96e82404` / auto-os 基面 `e1ab981` | reviewed_commit: auto-os `6881fb4` | findings:
无 needs_fix；复审抽查：flow-diagram 原始页 vs 修复页同一命令（退出 5 vs 0）、020 seek 后 10 个
`OnTime` 样本、027 长观察 9 个 `BootTick`；健康检查：auto-os 改动为数据/注释与页面装配，无调试
打印，无语言/API 改动；`index` 既有红不归本计划 | next: merge。

2026-11-29 stage: merge | outcome: pass | landed: auto-os master `6881fb4`（`e1ab981..6881fb4`
ff-only）；auto-lang 记账 `909915d0a`/`2df5214da`；auto-lang/auto-ui 无本计划代码改动 | spec: m2-autoui SD-01 新节 | debts: D-1152-01
CLOSED、D-1154-02 CLOSED、D-1159-02 OPEN、D-985-W1-02 进展补记 | cleaned: `lang-1159` 组
（五树）经 `wt-guard` clean 后移除；`plan-artifacts/plan-1159` 折叠进本文后删除 |
regress due: 1159 非 10 倍数、无新里程碑 → 批量回归不触发 | next: 985 消费（§14 台账与签发）。

### 验证记录汇总（merge 收尾折叠）

| 用例 | 结果 | 关键读回 |
|---|---|---|
| V-01 012 | ✅ | 两源均 exit 0 / `errors=[]` / 41、43 帧；`a_h 7→6→5`；1158 回归 2/2 |
| V-02 flow-diagram | ✅ | 原页 exit 5 `ObjectMissing`（7623–7631）→ 修复页 exit 0 / `errors=[]` / 42 帧；5 rect、5 path、7 标签；双实例边界 D-1159-02 |
| V-03 029 | ✅（真窗首扫） | exit 0 / `errors=[]` / 159 帧；`total 4`、`4 项内容 · 后端窗口`、`后端实时扫描 · 根目录`；窗口请求 1 组；close `closed=true` late/stale 0；搜索/打开/坏图按 117/1156 引用 |
| V-04 020 | ✅ | seek 161.61089（50%，02:41/05:23）+ 10 个 `OnTime` 样本 → 163.96097；FLAC `OnDuration 316.93332`；暂停冻结 0.2500837 / 恢复；close `closed=true` |
| V-05 027 | ✅（读面） | 9 `BootTick`、`booting=false`、授权根、`2 个项目`、`file_request_revision 1`、159 帧；close 后模型清空；写/拒绝按 114 引用 |
| V-06 | ✅ | 上表 + 相邻四图表页（30/33/33/33 帧）；index 既有红（D-985-W1-02） |

## 10. 待澄清事项

- **D-1159-02**：受检桌面车道拒绝同一页的第二个有状态组件实例（`ace.desktop.widget-state-sites`），
  flow-diagram 页因此只挂一个实例。关闭条件=两个实例按站点各自持有状态并挂载；owner=AutoUI 受检
  桌面车道（state site 键）+ AutoLang 包面实例数（当前 `instances: 1` 固定）。
- **029 真窗键入**：本工具不能向官方 CollectionView 内部搜索框键入（`type` 未路由出
  `SearchInput`），Unicode 筛选与搜索仍以 117 原真窗收据与 1156 进程内用例为证；若后续需要
  同入口真窗搜索，应在宿主/驾驭件补输入路由，不在页面侧绕。
- **027 写面**：本入口只在读面取证；create/copy/rename/delete 与根外拒绝以 114 原官方入口收据为
  依据，入口不同（`auto run --render vm` + `AUTO_FILE_MANAGER_ROOT/WRITES`）。
- **index 页**：当前 master 仍报 `source.age.structure: expected spacer at the declared bare-tag
  slot @719`，属 D-985-W1-02 未闭项；1152 的绿收据取自其分支二进制，旧提交在当前 auto-lang 上
  不能编译（E0046），无法在主线复现。