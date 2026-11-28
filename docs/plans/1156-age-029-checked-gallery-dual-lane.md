---
plan_id: PLAN-1156
status: executing
feature_name: 029 相册受检整页装载与双端验收
author: [Codex]
created_at: 2026-11-28
updated_at: 2026-11-28
plan_revision: 1
depends_on: [PLAN-1135]
supersedes_spec_components: [docs/specs/ace-migration/m2-age.md, docs/specs/ace-migration/m2-autoui.md]
new_spec_components: []
touched_goals: [GOAL-007]
affects: [ace-migration, auto-media-core, auto-ui]
current_step: 3
total_steps: 7
---

# [PLAN-1156] 029 相册受检整页装载与双端验收

## 0. 变更摘要

接收 PLAN-1135 r3 延后的 029 整页双端验收、产品回归和规模计量。定位并解决 AGE 包面 Unicode 记录字面量（D-1135-12）与 AV 所有权验证资源（D-1135-11）。真实原页的收据交 985 的 W1 对账，1135 已交服务、数据源和组件证据可复用。

## 1. 目标

原 `029-photo-gallery` 同源项目在 Windows 受检 AV/Iced merged 与受检 A2Vue/Chromium split 上实际装载和操作，并从真实照片后端消费有界窗口。保留原 Unicode 文案、目录筛选与排序、跳页、选择、查看器、收藏与权限，按 1135 冻结的 1,000／10,000 项档位量化真实产品行为。

D-1135-15 的 A2Vue 通用键盘导航仍单独承接，Iced 键盘验收留在本包。D-1135-13 的旧 VM 查看器问题、D-1135-16/17 的通用异步宿主增强、其它 W1 产品按原归属。本计划验收仍须记录 A2Vue 键盘已知状态，按适用范围向 985 交证。

## 2. 架构方案

从原 029 的项目装配、AGE CST 与 handler lowering、MIR 验证，到 Iced 实窗和浏览器生成的 split 前端及真实照片服务。Unicode 问题按同形原例对照定位首错并修本层。资源问题先确认调用方选择的验证配置和失败的资源项，再对比原 handler 的 MIR 与所有权分析数据，优先复用已有预算路径或减少实测冗余。前端窗口、API 和资源 ID 沿 1135 已交合同贯通。

## 3. 技术栈

AutoLang 的 `experimental/ace/crates/core/src/source/{cst,age_component.rs}`、`experimental/ace/crates/av/src/age_component.rs`、`av-core/src/{ownership.rs,contract.rs,mir_verify/}`，以及 AutoUI 的 `examples/ui/029-photo-gallery`、`crates/auto-ui-runtime/examples/ace_node_desktop_window.rs` 和真实浏览器脚手架。实施拟用 `D:/autostack/.wt/lang-1156/{auto-lang,auto-ui}`，按依赖准备同组 auto-down、auto-web。实施分支 `plan-1156-dev`，材料 `D:/autostack/plan-artifacts/plan-1156/`。

## 4. 需求分析与背景调查

2026-11-28 用户确认建立一份后继计划。本轮交付草案。权威为 [AGE 规范](../specs/ace-migration/m2-age.md)、[AutoUI 规范](../specs/ace-migration/m2-autoui.md)、[媒体窗口规范](../specs/auto-media-core/project.md) 与 [Design 61 §4–5](../design/61-age-ui-async-and-viewport-query.md)。已知来源是 [1135 归档 §9](archive/1135-age-ui-viewport-query-photo-gallery.md) 的 auto-lang `cbbc45e47`、auto-ui `bb1b3d7c` 和 [债务清单](KNOWN-DEBT-AND-RISKS.md)。T-01 以当前两仓可追溯提交重新确认首错与加载配置。已有资料如下。

- D-1135-12 历史对照为 `tabs.push({id: "all", label: "全部", children: []})` 与同形 ASCII 版。原页的中文、符号和 emoji 文案需逐字节保留。1135 的临时材料已清理，从原源与归档记述重建最小复现。
- D-1135-11 历史 `VerifyMemory` 指向生成的 widget handler，估算约 30,315,984 字节。仓内存在不同的通用和 AGE 组件预算，T-01/T-03 实测 029 的实际入口、预算档位及 MIR 形状。先验证失败所属层，避免直接把历史数字套到当前路径。
- [1153](1153-age-w1-source-parsing-and-binding.md) 的其它 W1 源码修复可能共用前端。[1154](archive/1154-age-w1-av-types-and-ownership.md) 负责 027／029 标量控件属性的 owned clone（关联 D-1135-14）和 031-paint 的资源问题。与两案按失败阶段和实现范围约定唯一写入方。有正式同根修复即消费；只有当前 029 复现确实依赖的切片才按项等交付。T-01 可先执行，不等 1153/1154 整包归档。985 接实际 029 收据，W1 整体签发仍按原分母。[985 W1 对账](985-ace-m2-certification.md)

## 5. 详细设计

- **AGE 源入口**。冻结原 029 的 `GalApply` 字节与工程闭包。在与原包同一前端入口对拍同形 ASCII／Unicode 记录、合法 Unicode 加嵌套空列表及原页三处文案。单独试语法损坏的相邻案例，输出首个真实诊断和源码跨度。修复实际出错的 lexer、CST 或投影层，保留相邻规则和包可见性。
- **AV 验证**。记录失败 handler、实际验证档位、槽/块/所有权状态数量和估算。对比当前原 029、相邻小样和造成超限的样本，区分错误预算路由、代码放大与分析状态增长。复用现有合法档位或优化已定位开销，并检查 move/view、释放、别名与非法输入诊断保持。若正式容量仍需改变，提交实测及具体合同方案裁定，再进入相应改动。
- **产品入口**。固定源码与授权照片根。Iced 由真实窗口入口启动，Chromium 使用从同一项目生成的 split 前端与实际回环照片服务。对账真实视口、`rangeRequested`、HTTP/进程内请求、显示资源 ID 与选择/预览，验收输入交互和故障恢复。保留 D-1135-15 已知结论。
- **产品规模**。沿 1135 原固定视口需求 12、页大小 50、响应 64/在途 2/缓存 192 的定义。用独立清单生成排序和 ID 预期，复用固定种子、Unicode、同键跨页与跨窗筛选。对两个规模分别记录冷索引加首帧、同一快照热窗口、滚动与远端跳页的列目录调用、取行、传输条目/字节、驻留、构建和输入到帧时间。对照整页预取及可复验的归档旧路径；旧入口产品红按原债务记账。单独报告产品规模耗时，日常新增用例按仓规逐例计时。

### 规范增量

| ID | 动作 | 目标 | 拟登记规则 | 验收 |
|---|---|---|---|---|
| SD-01 | 按实证修订 | `docs/specs/ace-migration/m2-age.md` | 已验证的 AGE 包面 Unicode 用例、验证资源路径及诊断边界。 | AC-01/02/05 |
| SD-02 | 按实证修订 | `docs/specs/ace-migration/m2-autoui.md` | 原 029 两车道的整页、窗口和产品计量收据与具名未验项。 | AC-03/04/05 |

## 6. 测试设计

以下为待实施验证。编译器验证按实际触面使用已存在的固定组，跨仓端保留各自正式入口。T-01 钉工件、源码、平台、照片样本和命令，T-04 将旧案划定的用例加到现存夹具或新建整页入口。

| ID | 原义务及入口 | 预期与反控 |
|---|---|---|
| V-01 | 受检包入口复跑原 029、`--source`/包基线和 Unicode/ASCII 相邻控制。T-02 按触面跑 `cargo t ace-source ace-syntax`。 | 同形合法源进后续编译，Unicode 文本原样到消费者；不完整记录或字符串具名拒绝，首错跨度指实际失败位置。 |
| V-02 | `NodeDesktopBridge::load_app` 原 029，当前生成 MIR 的 AV 验证入口，`cargo t ace-av` 和受影响生产/消费者组。 | 原 handler 在批准的配置内通过。等价行为保持，越预算仍报实际资源码，非法移动/所有权反控继续在相应阶段拒绝。 |
| V-03 | 1135 V-02。原 029 经 `ace_node_desktop_window --project`，以及 `AUTO_UI_ACE_WEB_E2E=1` 的受检 split 浏览器整页。 | 窗口取数、首屏、滚动、跳页、变列、换目录、筛选、空态和 Iced 越窗有真实证据。首屏请求是 `[0,12)` 的真子区间，滚前累计 <50；首屏整页预取对照被拒。 |
| V-04 | 1135 V-03 的 029 产品腿。带真实预览、收藏与跨目录授权数据，复用同版本延迟/卸载、失败重试及快照失效证据，再走原产品入口。 | 实际 ID、查看器、收藏与权限一致。旧结果零发布，失败后可重试且无关窗口保留，卸载结算。适用的直接 029 路径逐项记证。 |
| V-05 | 1135 V-04。原 029 固定视口、两车道的 1,000／10,000 项冷／热／滚动／远端跳页。1135 服务层计数作对照。 | 冷建索引一次，同一快照热请求新增列目录次数为零。两档在相同需求上的取行、传输项与前端构建量相同；热路径保持响应、在途及缓存上限。输出真实分段计数、字节及耗时。 |

AutoUI 使用 `plan1135_gallery_runtime`、`plan1135_in_flight`、`plan1135_collection_seam`、`plan1135_collection_chrome` 及实际受影响的 117 查看器消费者。AutoLang 的 `auto-media-core`、`api` 组按服务触面选用。最终以实际改动选固定组并集，保留基线红、具名不适用和产品规模输出，记录真正执行的 Iced/Chromium 终态。

## 7. 验收标准

| ID | owner_stage | 条件 |
|---|---|---|
| AC-01 | work | 原 Unicode 源通过真实 AGE 包入口，字符串和错误阶段/跨度可验，D-1135-12 有独立正负控。V-01。 |
| AC-02 | work | 原 handler 经合法受检路径装载，验证资源与所有权反控成立。D-1135-11 以真实原项目装载和验证证据关闭。V-02。 |
| AC-03 | work | 原页两端通过 1135 V-02 和 V-03 的产品判据，现有支持边界逐项明示，迟到/失效/失败与原交互取真实证据。V-03/04。 |
| AC-04 | work | 原页双端规模计量与 1135 原条件一致，冷/热/驻留/构建、帧延迟、资源上限和失败对照均可复核。V-03/05。 |
| AC-05 | review | 对同一冻结版本核所有正负控、日常用例费用、原项目/数据身份与未关闭的另项债务，复核规范增量。 |
| AC-06 | merge | 核实际落地身份及受影响验证，沉淀规范、关闭已实测债务、交 985 W1 具名证据并归档清理。 |

## 8. 执行步骤

实施开始时如有任务面板，登记下列任务 ID。

- [x] T-01 冻结原页和实际首错
  - **授权**（/auto-plan-goal，2026-11-28）：用户以 `/goal 完成计划1156` 授权整条链路（worktree、复审、有界修复、合入）。
  - **冻结身份**：auto-lang master `87e8558d4`、auto-ui master `bb1b3d7c`、auto-web `5d97406`、auto-down `456c86a`；工作组 `D:/autostack/.wt/lang-1156/{auto-lang,auto-ui,auto-web,auto-down}`，分支 `plan-1156-dev`（auto-ui 同名）。入口：auto-ui `examples/ui/029-photo-gallery/src/front/app.at`（1223 行）经 `NodeDesktopBridge::load_app`。
  - **授权记录于 §4**：1153 的工作组已存在（仅一个未提交探针，无提交），1154/1155 无工作组；本计划不动它们。T-02/T-03 中与 1154 重叠的 D-1135-14 切片由本计划交付（029 复现确实依赖）。
  - **实际首错与 1135 记述不同**，逐道门（每道都用探针实测、再缩到语言侧最小复现）：
    1. `source.syntax: expected statement, found `try``——顶层普通 `fn photo_gallery_saved_favorites` 的 `try/catch`（1135 为旧 VM 车道在 `07dfd38f` 引入）。`age-package` 裁剪的 `stmt` 不含 `try-stmt`（规则定义与 `stmt` 里引用它的 `alt` 各有一份 profile 集）。
    2. `source.syntax: expected `fn`, found `widget``——**D-1135-12 重定因**：不是记录字面量里的中文。auto-ui `ace_source_prep::rewrite_package_list_params` 把「`widget ` 之后第一个 `(`」（实为 `msg` 里 `SetAccent(str)`）到视图里第一个 `) {` 之间约 6 KB 当作参数表，把 model 的 `= []` 改成 `List<…>`、把注释改坏。触发它前置条件（`src.contains(": []")`）的恰是 `GalApply` 里 `children: []` 记录字面量——所以 1135 的二分把那几句 push 误认为元凶；ASCII 版同样失败，去掉 `children: []` 即过。用 `age-package` 语法直接解析 prep 后的 app 单元：零错误。
    3. `source.age.widget-prop-value: widget property `records` requires a value expression`——包控件属性的条件值（1135 加的 `records: if .win_view { .store.records } else { .gal_records }`，另有 `itemCount`/`itemOffset` 两处）。
    4. `verify.type-mismatch: asset_browser:105:31: owned clone requires the same owned source and result type`——**D-1135-14 的根因**：resolver 在 `let` 绑定里读只读槽（widget 输入参数 / view-data 快照）时，文本走 `.clone()`，其余一律包成 `OwnedClone`，bool/int/float 标量也被包。
    5. `verify widget runtime MIR: Resource { kind: VerifyMemory, … runtime_handler_0_4 needs ~33756576 bytes, above the frozen 16777216 budget }`——**D-1135-11 的根因是预算路由**：`verify_analysis_budget()` 以语义标记 `ac.age.elem-view.v1` 分档，而 `lower_checked_age_package` 对带 `av.language-values/1` 的动态包面有意不挂该标记（两套能力集互斥），同一批 029 handler 因此从 AGE 档（256 MB，PLAN-117 正是按 029 的 GalApply 上调）落回 16 MB 基线档。实测构成：n=2434 槽、462 块、340 token 槽、sw=rw=39；状态估算里 token 根矩阵 340×39×8≈106 KB 占主导，×6 份 ×462 块。实际存储是每块 in/out 两份、token 事实稀疏。
  - **修复（auto-lang，均带语言侧回归例 `tests/cases/plan1156_age_029_checked_page.rs`，红/绿相已逐项撤掉修复复跑核实）**：门 1 把 `age-package` 加进 `try-stmt`/`catch-clause`/`catch-bind`/`finally-clause`/`r-finally` 及 `stmt` 里引用它的 `alt`；门 3 包控件属性的条件值转成表达式形 `If`，求值函数各臂经受检语句分支 `return`（静态与运行态两处共用 `conditional_entry_expr`；`for` 内的条件值具名拒绝）；门 4 只读槽读取只对 owned 类型克隆；门 5 `verify_analysis_budget()` 把 AGE 包面动态线（`av.shared-collection-args/1`）也路由到 AGE 档，档位数值不变（av-core `mir::verify_budget_tier_tests`）。
  - **修复（auto-ui）**：门 2 `rewrite_package_list_params` 的参数括号只取紧跟 widget 名字的 `(`（`plan1156_list_params_paren_follows_the_widget_name`）。
  - **结果**：`NodeDesktopBridge::load_app` 对原 029 工程 `LOADED`；`ace_node_desktop_window --project` 起真窗并产出首帧模型（57 个元素，标签含「相册」「加载中…」「第 1 / 1 页」）。
  - **T-04 运行期门（merged，原页在夹具照片根上装载后由宿主发 `OpenGallery`）**，逐道实测：
    - R1 `OpenGallery → ReloadDir` 的裸 `Http.get_json("/api/photos/scan?dir=…")` 报 `unsupported url scheme (plain http only)`：受检车道只认 `auto:back:` 作用域形与绝对 `http://`；相对路径在旧 VM 车道由 `resolve_http_base_url` 解析到应用自己的后端。修：有受检后端的车道上，仍为相对的路径并入作用域形（`ace_state_bridge.rs`）。
    - R2 进程内 `native_json` 对 GET 强制要求 `?` 且查询必须是 JSON 对象（受检绑定自己的写法），页面的 `?dir=` 被判 `invalid checked backend request`。修：JSON 对象照旧，其余查询文本原样透传（与 split 线上写法一致），无查询也接受。
    - R3 进程内路径只把照片**查询**臂按会话身份直答，`/api/photos/scan` 落 `404 no-route`。修：整条原生照片臂（scan/thumb/full/窗口查询）按同一身份直答。
    - R4 `dyn-take operand holds record (admission violation)`：调用栈是 AssetBrowser 自己的 `collection_items → ab_collection_items`，按动态记录读 `records[i].field`；窗口化模式下页面把 `.store.records`（`photo_window` 应答的定型记录 `GalleryRecord`）直接传了进去。动态成员读取（`ObjectGet`）只认对象映射；曾试过在运行期把定型记录转成对象，但记录值上的类型号在当前模块类型表里指向别处，取不到字段名，已撤回。按 AssetBrowser 文档合同（`records` 是 `{id, revision, label, kind, thumbnailUri, resourceRef}` 记录形状，旧 VM 因一切皆动态才接受定型记录）改在页面侧：`GalWinPublish` 把已载入窗口的定型行转成对象字面量放进 `.gal_records`，视图恒取 `records: .gal_records`（与非窗口化路径 `ReloadDir` 的 `plist` 同一做法；只转换窗口内的行）。**边界**：受检 AV 车道上定型记录不是动态对象，这条应进复审的具名边界。
    - 结果（merged，原工程 + 夹具 70 张）：`OpenGallery` 后 `status_label = 70 项内容 · 后端窗口`、`st_status = ready`、首个请求 `(0, 7)`（页面要 1 项，Store 取页首加余量 7，应答带页长 50）；投递首屏视口后网格请求 `[0, 27)`（`vr_end = 27`）。用例 `auto-ui-runtime/tests/plan1156_gallery_page.rs::p1156_the_original_gallery_reads_its_first_window_in_process`。
    - R5（已定性，非缺陷）第二次窗口请求 `[0,27)`：起初以为 `WinTake` 停在 `InFlight`。按墙钟重测：从投递视口到答案被采纳约 1.0–1.5 s、约 950 步（每次步进睡 1 ms），台账走到 `(14,"WinTake","Ok")`，`st_items_count = 27`、`st_need = false`。窗口内每个事件在实例 owner 线程上约 140–200 ms 才出结果（27 张卡片的真实网格每次都重算帧）。步进节奏更慢时会撞上页面 45 拍的放弃阈值（`win_busy` 复位一次后由后续动作重试）。T-04 其余交互用例须用「按条件步进」而不是 1135 的 `settle`（原页自带周期定时器，且 owner 是真实线程）。
    - R6（已定因，修复面在授权外，待裁定）**每事件约 100–150 ms 的帧成本撞上页面 0.9 s 的放弃阈值**。窗口内一次采纳要经过约 6 个事件（`GalRange`、`WinCheck`、`WinSend`、`WinCheck`、`Tick`、`WinTake`）；页面 `WinCheck` 的放弃逻辑是 45 拍 × 20 ms ≈ 0.9 s 墙钟，两者相抵，第二窗口的采纳时成时败（`p1156_the_original_gallery_reads_a_window_further_down` 多次失败：`st_items_count` 仍是 7；按墙钟慢步进的那次成功）。首个窗口只有 7 张卡片时事件很快，答案一被采纳即跳变。逐层实测（debug 构建，临时插桩已全部撤回）：
      1. 事件耗时几乎全在帧构建里的一次执行：CollectionView 的运行态视图函数 `d_p15_collection_view…_runtime_view_6`（会话入口 1718），每帧 70–140 ms，其余函数合计不到 20 ms。
      2. 该函数空结果区时约 9.4 千「步」；结果区有记录后约 63–96 万步。其中真正的指令约 17 万条，其余是字符串操作按字节计的拷贝量（每帧约 47 万字节）。
      3. 按函数聚合，指令与字节的大头都是标准库 `json_escape`（约 14.4 万指令、约 20 万字节/帧，逐字符处理且每字符拼接一次），其次是 CollectionView 视图片段（约 27 万字节）与 `cv_item_version`/`cv_binding`。来源是组件设计：每张卡片每帧都用字符串拼 JSON 绑定（`cv_binding` → `json_str`），每帧约 3.8–7.9 千个字符。
      4. 试过把 `stdlib/ace/std/json.at` 的 `json_escape` 改成整段切片拷贝（语义不变）：事件约 130→100 ms，步数 96→63 万，不够；而且该文件是 `packages/stdlib.rs` 头注标注的**冻结切片**（要求逐字节同源），改动已撤回，未入库。
      可选处置（都在本计划已授权的改动面之外，需裁定）：(i) 解冻并优化标准库 `json_escape`；(ii) 改官方 CollectionView 的绑定构造（不每帧逐卡拼 JSON，或计算属性每帧只求值一次）；(iii) 两项都做。仅调页面的放弃阈值会把性能问题盖住，不建议。
    - 排序切换在原页上正常（`ToggleSort` 后 `sort_label = 最早 ↑`）；跳页用例尚未跑到断言。
    - **新用例费用**：该用例实测 16.3 s，其中原页装载编译约 14 s（大 handler 内联后逐个过验证器），超出 2026-11-14 裁定的单例 ≤10 s。合并前需二选一：降低原页装载成本，或由用户对「原整页日例」另作裁定。当前不充 PASS 交付。
  - 工具与材料：`D:/autostack/plan-artifacts/plan-1156/`（target-lang、target-ui 两个 debug target；bisect/ 二分脚本与副本；units/、t01/ 导出的 prep 单元与失败解析输入转储）。
  - owner_stage: work。核 1135 两仓交付祖先和当前配对版本，沿原 `app.at`、桌面项目入口、浏览器生成链取基线。重建 Unicode/ASCII 对照，核 1153/1154 已交、在途及共享文件属主。交命令、真实首错与预算路由。V-01/02。
- [x] T-02 修复 Unicode 包面解析
  - owner_stage: work。依赖 T-01。按实际出错层修 `source/cst` 或包投影，原文案读取、非法近邻及前端固定组取证。AC-01。
  - **AC-01 结果**：D-1135-12 的「非 ASCII 字符串」记述是误判——记录字面量里的中文/emoji 在包面本就通过（`p1156_record_literal_keeps_its_unicode_text`：`全部`、`❤ 收藏` 与 `All` 三者同过）。真因在宿主 prep 的参数括号错位（见 T-01 门 2），修复在 auto-ui `ace_source_prep.rs`。语言侧另修了门 1（包面普通函数的 `try/catch`）。正控：`p1156_package_plain_fn_try_catch_compiles_and_a_dangling_try_is_named`（残缺的 `try` 仍按实际位置 `source.syntax` 拒绝，跨度 56）；反控见同例。红相：撤掉 binder 与语法改动后该两例失败。固定组 `ace-source`/`ace-syntax` 待机器空闲后跑（语法源变更会影响固定语法身份用例）。
- [x] T-03 收敛原页所有权验证
  - owner_stage: work。依赖 T-01，原页确认消费 T-02。以已定位的 handler、MIR 和预算路径处理 D-1135-11，复用 1154 同根正式修复，核 `ownership.rs` 相关负控。AC-02。
  - **AC-02 结果**：D-1135-11 是预算路由错误（见 T-01 门 5），档位数值未动；`ownership.rs` 零改动。原 handler `d_p3_appm3_app___age_p_hidden_runtime_handler_0_4` 估算 ~33.7 MB，在 AGE 档内，原页经 `load_app` 装载通过。负控：基线档仍是冻结的 16 MiB（`baseline_tier_is_the_frozen_16_mib`）。D-1135-14 的根因与修复见门 4（`p1156_bool_field_feeds_a_disabled_control_directly`，撤掉修复即失败）。1154 的会话已在 auto-ui 上跑 `plan1154_dump_029_use_rejec…`，复审时须与 1154 核对同一根因的唯一写入方。条件属性值（门 3）正控 `p1156_conditional_widget_property_compiles`，反控：`for` 内的条件值具名拒绝 `source.age.widget-prop-value`。固定组 `ace-av` 及受影响消费者组待跑。
- [ ] T-04 运行原 029 两条受检车道
  - owner_stage: work。依赖 T-02/03。复用 1135 的浏览器和 Iced 入口，补原整页测试路径，跑真实操作、窗口请求、选择/预览/收藏、权限和恢复。AC-03。
  - **进行中**。已过：原页在 Iced 受检车道的装载、首帧、首次窗口查询与网格的首个区间请求（merged）。未过：R5（见 §9 记录）、滚动/跳页/变列/换目录/筛选/空态/选择/查看器/收藏/权限/恢复、split 车道、A2Vue/Chromium 整页、新用例 ≤10 s。
- [ ] T-05 交原页规模与分段计量
  - owner_stage: work。依赖 T-04。以独立排序与固定视口跑两个规模和整页预取反控，两端交冷/热、驻留、构建和输入到帧数据。AC-04。
- [ ] T-06 独立复审交付范围
  - owner_stage: review。依赖 T-02–T-05。按两仓受审身份追 AC-01～04 证据并核规范增量和原义务。AC-05。
- [ ] T-07 合入、沉淀与交接
  - owner_stage: merge。依赖 T-06。合入后核两仓证据有效性，交 985 W1、更新具名债务和 Design 61 的已验链接，归档并按守卫清理。AC-06。

## 9. 复审记录

2026-11-28 stage: new | PLAN-1156 r1 | status: drafting | 0/7 | next: T-01，先核两仓当前配对与 1153/1154 的具体接缝。

`stage: goal | plan_id: PLAN-1156 | plan_revision: r1 | round: 1 | from: drafting | to: executing | status: executing | outcome: in_progress | worktree: D:/autostack/.wt/lang-1156/{auto-lang,auto-ui} | commit: auto-lang `3623ca526` / auto-ui `b9c35992`（计划分支检查点，未合入） | next: work（T-04 R5 → 固定组 → T-05）`

`stage: goal | plan_id: PLAN-1156 | plan_revision: r1 | round: 1 | from: executing | to: executing | status: executing | outcome: waiting | worktree: D:/autostack/.wt/lang-1156/{auto-lang,auto-ui} | commit: auto-lang `3623ca526` / auto-ui `b9c35992` | next: user（§10 第 1、2、3 项）`

`stage: goal | plan_id: PLAN-1156 | plan_revision: r1 | round: 5 | from: executing | to: executing | status: executing | outcome: waiting（第 3 个连续等待轮，按规程应转 blocked） | worktree: D:/autostack/.wt/lang-1156/{auto-lang,auto-ui} | commit: auto-lang `3623ca526` / auto-ui `b9c35992` | next: user（§10 第 1、2、3 项；无裁定则无新进展）`


## 10. 待澄清事项

D-1135-11 的阻断层与有效预算已由 T-01/T-03 实测定因（预算路由），见 §8/§9 记录。D-1135-15 仍按独立后续处理。

**等待用户裁定（2026-11-28，work 第 1 轮）**

**用户裁定（2026-11-29）**：`1b、2 由 1154 合入、3ii`。

- 第 1 项选 **(b)**：原整页产品用例作为显式集成档，单独计时并报告，不受日例 ≤10 s 约束；仍须逐例给出实测耗时。
- 第 2 项：D-1135-14 根因修复（resolver 对只读槽标量读包 `OwnedClone`）由 **PLAN-1154** 合入。1156 分支里的 `resolve.rs` 改动与用例 `p1156_bool_field_feeds_a_disabled_control_directly` 目前在 auto-lang `3623ca526` 内，是原页装载的依赖：1154 可直接摘取该部分；1156 合入前须以 master 为准去重，不重复落地。
- 第 3 项选 **(ii)**：改官方 CollectionView 的绑定构造（`packages/collection-view`），不每帧逐卡用字符串拼 JSON 绑定；标准库 `json_escape` 保持冻结不动。目标是让 `p1156_the_original_gallery_reads_a_window_further_down` 稳定通过。


1. **原整页用例与「新用例 ≤10 s」规则冲突。** 首个原 029 整页用例 `p1156_the_original_gallery_reads_its_first_window_in_process` 实测 16.3 s，其中页面装载编译约 14–18 s（原页的大 handler 内联后逐个过验证器，每次装载都重付）。2026-11-14 裁定要求新增用例含准备 ≤10.000 s，且不允许用 ignore/降档/记债务来豁免。T-04/T-05 要求的恰恰是原整页用例。可选处置：
   - (a) 本计划内先降低原页装载成本（定位验证器耗时主项并优化），再做其余用例；
   - (b) 用户对「原整页产品用例」另作裁定（例如允许它作为显式的集成/产品档，单独计时并报告）；
   - (c) 把整页交互与规模验收改为本计划的显式手工/产品入口证据（命令 + 退出码 + 分段计时写进计划），不新增日例。
   在裁定前，整页用例不充 PASS，work 不交接 review。

2. **D-1135-14 的唯一写入方。** 本计划已在 auto-lang 修复其根因（resolver 对只读槽标量读一律包 `OwnedClone`）并带回归例；PLAN-1154 的会话正在 auto-ui 上跑 `plan1154_dump_029_use_rejec…`。需要确认由谁合入这一根因修复，避免两边各交一份。

3. **T-04 的 R6 怎么修。** 每事件约 100–150 ms 的根因是「官方 CollectionView 每帧逐卡用字符串拼 JSON 绑定」乘「冻结的标准库 `json_escape` 逐字符拼接」（证据见 §9 的 T-04 记录 R6）。可选：(i) 解冻并优化标准库 `json_escape`；(ii) 改官方 CollectionView 的绑定构造；(iii) 两项都做。不裁定则 T-04 的滚动、跳页等交互在受检 Iced 车道上时成时败，无法稳定验收。

4. **设计选择请复审确认（不阻塞继续施工）。** 窗口化模式下 AssetBrowser 的 `records`：受检 AV 车道上定型记录不是动态对象（运行期也取不到字段名，无法转换），本计划把 029 `GalWinPublish` 改成按 AssetBrowser 的 r2 合同发布窗口内行的对象字面量（只转换窗口内的行）。若希望改为语言层的「定型记录可作动态对象读」，需要另立合同。

