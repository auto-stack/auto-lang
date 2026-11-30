---
plan_id: PLAN-1156
status: archived
completion_kind: delivered
feature_name: 029 相册受检整页装载与双端验收
author: [Codex]
created_at: 2026-11-28
updated_at: 2026-11-29
plan_revision: 1
depends_on: [PLAN-1135]
supersedes_spec_components: [docs/specs/ace-migration/m2-age.md, docs/specs/ace-migration/m2-autoui.md]
new_spec_components: []
touched_goals: [GOAL-007]
affects: [ace-migration, auto-media-core, auto-ui]
current_step: 7

reviewed_commit: auto-lang `62fc47a71` / auto-ui `ea449a89`（复审基线 `e3bcc7f8a` / `b1453b9f` 加整改；增量复审 pass，覆盖 auto-ui `70467299`，其后的 `ea449a89` 只还原三处布尔直写并跑过接缝与组件套件）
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
    - **R6 已修（2026-11-29，按裁定 ii，auto-ui `c6b37020`）**：官方 CollectionView 的 `rows` 从每帧重算的计算属性改为模型缓存，由 watch 写入；watch 每帧用语言自身的 `==` 逐字段比较新旧条目与列（`cv_same_items`/`cv_same_columns`），只有值变了才重建行和绑定（父组件每帧传入新列表，所以「变了」必须按值判定）。标准库 `json_escape` 未动。效果：窗口内每事件约 130→55–70 ms，窗口采纳约 0.3 s（debug 构建），落在页面 0.9 s 阈值内。既有消费者：`plan1135_collection_seam` 5/5、`plan114_widget_packages`（collection/asset_browser/viewport 过滤）7/7、auto-ui-tools `collection_view_component` + `asset_browser_component` 4/4，均通过（含「过期身份被拒」，绑定校验仍有效）。
    - **R7（已修，原页产品缺口，同提交）**：窗口化下 `ToggleSort` 只做 `store.Query` 就发布，既不取页首也不置 `win_busy`，定时器（条件 `win_busy`）不触发，新顺序永远等不到数据。按 `GalWinQuery` 的做法补齐（取 `(0,1)`、置忙）。
    - **当前整页用例（merged，`auto-ui-runtime/tests/plan1156_gallery_page.rs`，连跑 3 次全过）**：`…_reads_its_first_window_in_process`（首窗 `(0,7)`、网格 `[0,27)` 并采纳）、`…_reads_a_window_further_down`（滚到第 10–17 行，请求 `[24,50)` 在页尾截断，窗口仍是一个有界应答）、`…_sorts_the_windowed_source`（新代次、`mtime_asc`、快照更换、重投视口后 27 项）。按裁定 1b 属集成档，单例约 17–55 s（含约 14 s 装载），逐例耗时见表下。驱动方式是按条件步进，不是 1135 的 `settle`。
    - **R8（已修，auto-ui `8e8262439` 语言侧 / `9d1c6cd6`）嵌套条件臂**：页面把 `itemCount` 写成嵌套的条件值后，求值函数的臂仍是表达式形式的 `if`（不被降级）。`age_package.rs` 现把条件臂递归展开成逐臂 `return`；回归例 `p1156_conditional_widget_property_with_a_conditional_arm` 直接检查生成的求值函数（撤掉修复即红）。
    - **R9（已修，`9d1c6cd6`）窗口化下没有空态**：结果为空时页面把长度 0 交给浏览器，浏览器的空态只在「长度未知(-1)」时显示。页面在无长度时交 -1。
    - **R10（已修，`f4e500ea`）窗口化网格在真实渲染车道上来回震荡**：Chromium 实测，窗口移动时占位行无 key，Vue 先删后插、网格高度瞬变、浏览器夹住滚动位置，网格转而请求另一区间，两个窗口无限乒乓（5280→1794→4782…）。CollectionView 现在让每一行（卡片或占位）按页内逻辑位置作 key（`CollectionViewRow.slot`、`cv_rows_at`）。
    - **R11（已修，`3da9821b`）失败后不重试、也不报错**：浏览器车道上失败进 `catch`，但 `store.Sent()` 已提交，守卫看到「不需要且无应答」就收工；Iced 车道守卫放弃后无人发布，页面继续显示上一个好状态。页面现在把失败交给 `store.Failed`、在放弃后发布；失败写在页面自己的状态栏而不是浏览器的 `errorMessage`（浏览器带错误信息时拒绝一切区间请求，「滚动可重试」原本不成立）。
    - **A2Vue/Chromium 整页车道（`auto-ui-runtime/tests/plan1156_gallery_chrome.rs` + `examples/ui/ace-web-lane/tests/test_p1156_gallery_chrome.mjs`，`AUTO_UI_ACE_WEB_E2E=1`）**：原工程生成的受检 SFC（约 5 MB）在真实 Chromium 里运行，后端走受检 back proxy 的真实回环（JSON 请求需预检而代理不答，故由夹具服务器同源转发）。日常档 `…_generates_its_checked_page` 11.8 s；浏览器档 `…_runs_in_chromium` 约 25–33 s：首窗 `(0,7)`、网格 `(0,21)`（1400 px 三列）、一列滚动请求 `(33,17)` 且滚动位置保持、3 次失败读取后停止并显示失败、再滚动恢复 `(3,18)`、点卡片选中 `img_036`、「查看大图」进查看器并发邻居请求；键盘 End 为报告项（D-1135-15，与 1135 一致）。图标是具名空桩（同 1135 夹具）；样式由本机 Tailwind 3.4 按该 SFC 生成。**门槛（复审整改后）**：选择、进查看器、失败提示都是硬门槛，任何软步骤不过即失败；键盘 End 仍是报告项。冻结提交上的报告（`r2-ui-1.log`）：`first` 窗口 `[[0,7],[0,21]]`、三列 21 卡、状态「70 项内容 · 后端窗口」；`narrow-scrolled` 请求 `[33,17]`、一列 17 卡、scrollTop 5280；`failed` 发出 `[[13,18]×3]`、3 次失败读、页面文本「窗口读取失败，滚动或重新查询可重试」；`recovered` 请求 `[3,18]`、18 卡；`select` 选中 `img_036`、「查看大图」可用；`open` 查看器打开、邻居请求 1 次；`end` 报告「按键到达组件但未动作（D-1135-15）」；`softFailures: []`。
    - **新用例费用**：原整页用例按裁定 1b 属集成档，单独计时（表见下）；默认档里与 029 相关的新增日常用例是浏览器生成一例（约 9 s）和语言侧 5 例 + av-core 2 例（各 <1 s）。
  - 工具与材料：`D:/autostack/plan-artifacts/plan-1156/`（target-lang、target-ui 两个 debug target；bisect/ 二分脚本与副本；units/、t01/ 导出的 prep 单元与失败解析输入转储；规模计量四组日志 `scale-*.log`、整页与浏览器档日志 `page-r13.log`、`consumers-r12.log`、固定组日志 `group-*.log`）。固定组按入口要求在 worktree 自己的 target 里跑。
  - owner_stage: work。核 1135 两仓交付祖先和当前配对版本，沿原 `app.at`、桌面项目入口、浏览器生成链取基线。重建 Unicode/ASCII 对照，核 1153/1154 已交、在途及共享文件属主。交命令、真实首错与预算路由。V-01/02。
- [x] T-02 修复 Unicode 包面解析
  - owner_stage: work。依赖 T-01。按实际出错层修 `source/cst` 或包投影，原文案读取、非法近邻及前端固定组取证。AC-01。
  - **AC-01 结果**：D-1135-12 的「非 ASCII 字符串」记述是误判——记录字面量里的中文/emoji 在包面本就通过（`p1156_record_literal_keeps_its_unicode_text`：`全部`、`❤ 收藏` 与 `All` 三者同过）。真因在宿主 prep 的参数括号错位（见 T-01 门 2），修复在 auto-ui `ace_source_prep.rs`。语言侧另修了门 1（包面普通函数的 `try/catch`）。正控：`p1156_package_plain_fn_try_catch_compiles_and_a_dangling_try_is_named`（残缺的 `try` 仍按实际位置 `source.syntax` 拒绝，跨度 56）；反控见同例。红相：撤掉 binder 与语法改动后该两例失败。**反控现状（复审收紧后如实断言）**：widget 块里残缺的列表字面量仍被拒，但报的是包面通用错误（`source.syntax: expected fn, found widget`，跨度 1..7），不指出出错位置——已知限制，债务候选 D-1156-04。**V-01 的现状（增量复审标注）**：V-01 要求「首错跨度指实际失败位置」——函数体内的残缺 `try` 定位准确（跨度 56）；widget 块内处理块语句里的残缺列表**只报包面通用错误、不指出位置**，是已知限制（D-1156-04），不算满足 V-01 的这一半。固定组结果见下方「固定组收据」。**去重后的事实**：包面 `try/catch` 的语法改动（`grammars/auto-source.at`）已随 PLAN-1154 进入 master，合并后 1156 分支相对 master 在语法文件上零差异，语法身份钉由 1154 重基线；语言侧本计划自己保留的只有包控件条件属性值（`age_package.rs` + `widget_runtime.rs`）与回归例。
- [x] T-03 收敛原页所有权验证
  - owner_stage: work。依赖 T-01，原页确认消费 T-02。以已定位的 handler、MIR 和预算路径处理 D-1135-11，复用 1154 同根正式修复，核 `ownership.rs` 相关负控。AC-02。
  - **AC-02 结果**：D-1135-11 是预算路由错误（见 T-01 门 5），档位数值未动；`ownership.rs` 零改动。原 handler `d_p3_appm3_app___age_p_hidden_runtime_handler_0_4` 估算 ~33.7 MB，在 AGE 档内，原页经 `load_app` 装载通过。负控：基线档仍是冻结的 16 MiB（`baseline_tier_is_the_frozen_16_mib`）。**范围明示（复审 R-8）**：这是把整条 AGE 包面动态线（`av.shared-collection-args/1`，仅 `lower_checked_age_package` 挂载）从 16 MiB 档改到 256 MiB 档，该线上所有包 handler 都按 256 MiB 估算，不只 029（029 实测约 33.7 MB）；两档数值本身未动，已写入 m2-age §12。D-1135-14 的根因见门 4；其正式修复与回归例（`plan1154_bool_attr_scalar_read.rs`）已由 PLAN-1154 合入 master。按用户裁定「由 1154 合入」，1156 已把 master 并入计划分支（auto-lang `e3bcc7f8a`），`resolve.rs` 整体采用 1154 的版本（相对 master 零差异），1156 自己的那条重复回归例 `p1156_bool_field_feeds_a_disabled_control_directly` 已撤掉。条件属性值（门 3）正控 `p1156_conditional_widget_property_compiles`，反控：`for` 内的条件值具名拒绝 `source.age.widget-prop-value`。固定组 `ace-av` 及受影响消费者组结果见下方「固定组收据」。

**固定组收据（2026-11-29，auto-lang 计划分支并入 master `7a5eb7b7e` 之后，入口 `python scripts/fixed-tests.py <组> --prepare-only` → `cargo t <组>`，在 worktree 自己的 target 里跑）**：

| 组 | 结果 | 说明 |
| --- | --- | --- |
| `ace-syntax` | PASS | 裁剪身份钉在 master 上已由 1154 重基线，合并后本分支语法文件零差异。 |
| `ace-source` | 1174 例：1172 过、2 红、1 条件排除 | 两红与本计划无关且为 **master 存量红**（在主检出 `7a5eb7b7e` 上以同断言同值复现）：`packages_reject_private_access_const_assign_store_export_and_templates`（`source.module-missing` ≠ `source.module-path`）、`age_package_legacy_list_default_types_match_their_elements`（`packages.rs:872` 参数类型断言）。不充 PASS，记为既有问题（§10 第 6 项）。 |
| `ace-av` | 1904 例：1889 过、15 红、33 条件排除 | 15 红全部在 `c_provider_1125`（8）与 `py_lane_probe_1094`（7）：外部 provider 的准备件缺席（`closure missing at …parity1093_c.descriptor.json (run the av-providers prepare lane)`）。**master 同红**（主检出上同两组 15/15 失败）。环境归因，不充 PASS。本计划新增的预算路由正反控（`verify_budget_tier_tests`）在过的一侧。 |

Windows 环境不执行 Linux/WSL 用例的裁定照常适用；上述「条件排除」是组内原有的 ignored／平台条件，未改动。
    - **R12（已修，auto-ui `a8482ce9`）10,000 项启动即败**：T-05 首跑 10,000 项时原页在 `OpenGallery` 就报 `http.client: get-json response exceeded the json value budget`。窗口视图仍整目录拉 `/api/photos/scan`（只为取子目录树与「根目录缺席」态，条目解析完即丢弃）；1,000 项的应答约 555 KB 能过受检 AV 的 JSON 值节点上限（65,536），10,000 项约 11 万节点被拒。上限是冻结资源，未动。修：窗口视图只请求目录摘要（scan 加 `entries=0`；原生 scan 臂照旧列目录，只是不应答条目——省的是传输与前端解析，服务端列目录的成本没省；窗口索引由查询服务建，不是 scan。页面的 `ReloadDir` 在 `.win && .win_view` 时带上，收藏夹视图与旧 VM 车道仍取整目录）。旧 VM 车道的 scan 忽略该参数，行为不变。回归例 `p1156_the_windowed_page_asks_for_the_directory_summary_not_the_directory`（启动恰一次 scan 且是摘要形）。
    - **R13（已修，auto-ui `fdf8f8c9`）越出照片根的目录请求让页面停在错误数据上**：浏览器请求 `dir:..` 时服务正确回 400，但 400 在受检桌面子车道是一个不进 `catch` 的语言层 `Error`，`GalQuery` 处理器在 `GalWinQuery → ReloadDir` 处中断：页面已切到 `dir = ".."`，却继续显示上一目录的 27 项，没有任何提示。修在页面入口：`dir:` 目录只可能来自页面自己发布的目录树（服务列出的授权根内子目录），不在表里的目录请求在发出任何读之前按名拒绝，窗口状态行给出「查询被拒绝：目录不在授权根内」（后端未就绪、目录表为空时改为「查询未执行：相册目录未就绪」），下一次被接受的查询清除。该规则对旧 VM 车道同样适用（分类树本就由同一张目录表生成）。回归例 `p1156_the_original_gallery_refuses_a_folder_outside_the_photo_root`（merged + split 两车道：留在原目录、不出读、无处理器失败、提示可见、回到「全部」后恢复）；服务端对照在同一用例的 split 车道里（默认档：直接问 `scan?dir=..` 得 400）。**具名边界**：桌面子车道上 HTTP 失败不是可捕获的错误，页面无法在自己的处理器里兜住它；本例靠「不发出会被拒的读」规避，其余读取（窗口、缩略图）被服务拒绝时仍会中断处理器（见 §10 第 5 项）。
    - **Iced 车道现共 13 例**（`plan1156_gallery_page.rs`，最近一次整跑 13/13，376 s）：merged 11 例（首窗、滚动、排序、跳末页、选择→收藏→查看→下一张→返回、搜索、换目录（含过期代次被拒）、空态与恢复、变列、失败重试与恢复、目录摘要、越权目录拒绝）+ split 2 例（首窗/滚动/末页走真实回环；越权目录拒绝）。换目录在页面边界投递浏览器的目录请求（目录树在 AssetBrowser 内部，未模拟树上的点击）。搜索一例在一次整跑里首红（机器繁忙时事件时序：`DoSearch` 后搜索词未生效），隔离重放 2 次绿、其后整跑绿；按「首次红／重放绿」记账。
    - **逐例耗时（集成档，裁定 1b；debug 构建，机器有其它会话占用）**：

      | Iced 例 | 秒 | | Iced 例 | 秒 |
      | --- | --- | --- | --- | --- |
      | reads_its_first_window_in_process | 19.6 | | changes_directory | 37.0 |
      | reads_a_window_further_down | 21.6 | | filters_by_search_text | 20.1 |
      | sorts_the_windowed_source | 31.7 | | jumps_to_the_last_page | 19.8 |
      | selects_favorites_opens_and_steps | 25.7 | | refuses_a_folder_outside_the_photo_root | 44.4（两次装载） |
      | shows_an_empty_state_and_recovers | 26.1 | | changes_columns | 32.0 |
      | retries_a_failed_window_and_recovers | 38.9 | | walks_windows_over_loopback | 38.4 |
      | asks_for_the_directory_summary | 21.1 | | | |

      每例都含一次原页装载（约 15–30 s，大 handler 内联后逐个过验证器），交互本身约 1–15 s。
    - **驾驭件**：整页驾驭逻辑抽到 `tests/support/p1156_gallery.rs`（`Gallery`：打开、按条件步进、按消息名点击、投递视口、向真实 CollectionView 投递卡片事件、输入、投递浏览器的目录请求、读帧标签），整页用例与规模计量共用。
  - **具名未验项**：卸载结算（沿用 1135 同版本证据，原页未测）；CollectionView 行缓存对原地修改列表元素的触发（D-1156-02）；大目录下的收藏夹（D-1156-01）。
  - **AC-03 结果**：两车道通过，但有一条**具名边界**：下面说的「Iced 车道 13 例」是**进程内驾驭**（merged/split），视口几何与卡片点击由宿主投递给页面与真实的 CollectionView，**不是真窗里的滚动与点击**；真窗入口 `ace_node_desktop_window --project` 只有 T-01 的首帧模型证据。Iced merged/split 13 例、A2Vue/Chromium 2 例全绿（Chromium 一例在没有 `AUTO_UI_ACE_WEB_E2E=1` 时直接返回、默认档算 PASS 但什么都没验——与 1135 同一惯例，**默认档不充 PASS**）；首屏请求是 `(0,7)`（页面要 1 项，Store 取页首加余量），网格首个区间 `[0,27)`／Chromium `[0,21)`，滚前累计 27 < 50；整页预取对照被拒（R12：10,000 项整目录应答超出 JSON 值预算，页面改为不请求）。迟到的应答按序号丢弃并重读当前窗口、过期代次被拒（换目录例）、失败后可重试（失败重试例、Chromium 3 次失败读取后恢复），无关窗口保留。**未在本计划内取证**：卸载结算（沿用 1135 同版本证据，原页未另测）；D-1135-13 查看器问题在受检车道不复现（仅旧 VM）；D-1135-15 键盘 End 仍是报告项。受影响消费者：`plan1135_collection_seam` 5/5、`plan114_widget_packages`（collection/asset/scan 请求行）6/6、auto-ui-tools `collection_view_component` + `asset_browser_component` 4/4。
- [x] T-04 运行原 029 两条受检车道
  - owner_stage: work。依赖 T-02/03。复用 1135 的浏览器和 Iced 入口，补原整页测试路径，跑真实操作、窗口请求、选择/预览/收藏、权限和恢复。AC-03。
  - 结果见 T-01 运行期门 R1–R13 与 AC-03 结果。
- [x] T-05 交原页规模与分段计量
  - owner_stage: work。依赖 T-04。以独立排序与固定视口跑两个规模和整页预取反控，两端交冷/热、驻留、构建和输入到帧数据。AC-04。
  - **AC-04 结果**。「输入到帧」已补量（下表），帧延迟以该读数与 R6 的事件耗时复核。用例 `auto-ui-runtime/tests/plan1156_gallery_scale.rs`（集成档，默认 ignore：`P1156_SCALE=<项数> P1156_LANE=<merged|split>`），固定视口需求 12、页大小 50、响应 64／在途 2／缓存 192。固定需求序列：冷启动（建索引 + 首窗 `(0,7)`）→ 首屏视口 `[0,15)` → 同一快照再投同一视口 → 滚到当前窗口未覆盖的区间 → 分页控件跳末页。四组各跑一次全过：

    | 车道 | 项数 | 装载 ms | 冷 ms | 首屏 ms | 热窗口 ms | 滚动 ms（输入到帧） | 跳末页 ms（输入到帧） | 窗口请求（冷/首屏/滚动/跳页） | 请求取行 | 窗口应答字节 | 建索引 / 命中 | 在途峰值 | 驻留 / 缓存 | 收藏夹切换 |
    | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
    | merged | 1,000 | 17,575 | 534 | 1,068 | 299 | 1,601（1,614） | 454（458） | 10（1/2/3/4） | 150 | — | 1 / 3 | 1 | 26 / 26 | 正常（0 个失败事件） |
    | split | 1,000 | 17,231 | 411 | 1,220 | 290 | 1,311（1,320） | 411（441） | 10（1/2/3/4） | 150 | 27,925 | 1 / 3 | 1 | 26 / 26 | 正常（0 个失败事件） |
    | merged | 10,000 | 19,071 | 2,134 | 981 | 297 | 1,271（1,279） | 472（480） | 10（1/2/3/4） | 150 | — | 1 / 3 | 1 | 26 / 26 | **失败**（1 个处理器失败事件，页面留在「全部」） |
    | split | 10,000 | 18,494 | 2,139 | 1,107 | 299 | 1,472（1,479） | 456（460） | 10（1/2/3/4） | 150 | 27,954 | 1 / 3 | 1 | 26 / 26 | **失败**（同左） |

    （上表是复审整改后、冻结提交上的读数；日志 `r2-scale-*.log`。此前一轮读数见本节末「历史读数」。）
    - **读数**：冷启动只建一次索引，同一快照上的热请求新增列目录次数为零（建索引仍为 1，索引命中 +1）；两档在相同需求上取行、传输项、请求数与前端构建量完全相同（10 次窗口请求、请求取行 150、各阶段 1／2／3／4 次），冷启动耗时随目录变大（1,000 项约 0.4–0.5 s → 10,000 项约 2.1 s），其余各项与规模无关；单次应答最多 26 项（≤64）、在途峰值 1（≤2）、驻留窗口与缓存上限 26（≤192）。**输入到帧**（口径：从投递输入起，到页面采纳新窗口后第一帧标签发生变化为止；读数等于窗口采纳时间加至多一步，沿途每个事件的帧构建成本都计入，**不含真实窗口的绘制与呈现延迟**）：滚动 1.3–1.6 s、跳末页 0.44–0.48 s，采纳后到出帧只多 4–30 ms。跳页的判据是特定页码标签，准确；滚动的判据是「标签集合有变化」，不特指新行，该读数只作参考。
    - **断言（复审整改后每条都是用例里的硬断言，不只是报告）**：建索引 `== 1`、索引命中 `== 3`、窗口请求 `== 10` 且各阶段 `1/2/3/4`、请求取行 `== 150`、驻留窗口 `≤ 64`、缓存 `≤ 192`、在途峰值 `≤ 2`、热窗口零新请求。口径：「请求取行」是请求里 `limit` 之和（页面要的行数），不是服务实际读取的行数；「驻留窗口」量的是页面状态 `st_items_count` 在各阶段末的采样。
    - **窗口请求多于需求次数的原因**：每个需求由页面按「页首 + 余量」与网格视口分别发一次（冷 1、首屏 2、滚动 3、跳页 4），都落在响应与在途上限内；重试与代次重读计入所在阶段。
    - **收藏夹（具名边界，D-1156-01）**：收藏夹视图是整目录的客户端列表（D-1135-1），不走窗口；计量末尾的探针实测 1,000 项切换正常、10,000 项切换失败（处理器在整目录 scan 处中断，见 §10 第 5 项）。只报告，不设门槛；不在本计划范围内修。
    - **整页预取对照**：同一目录的 `/api/photos/scan?dir=` 应答 1,000 项为 555 KB（555,274 字节）、10,000 项为 5.59 MB，即约 559 字节/项；窗口侧同一走查合计约 28 KB，且不随目录大小变化。10,000 项的整份条目在受检前端被 JSON 值预算拒绝（R12）。
    - **字节口径**：合并车道没有回环代理，应答字节由分体车道代表（同一份服务代码；把页面发出的每个窗口请求原样重放给页面自己的代理，经 node 客户端——裸 TCP 客户端得不到应答，代理的监听只被页面侧驱动）。
    - **口径**：`load_ms` 含夹具生成、车道与页面编译装载。debug 构建，机器上有其它会话。
    - **历史读数（R12/R13 之前的一轮，`scale-*.log`，保留备查）**：四组计数与上表逐项相同；耗时 merged 1,000 为冷 1,146 / 首屏 6,118 / 热 3,378 / 滚 3,569 / 跳 1,716 ms（该次机器繁忙），split 1,000 为 401 / 1,070 / 301 / 1,430 / 446，merged 10,000 为 2,160 / 944 / 300 / 1,355 / 459，split 10,000 为 1,894 / 1,094 / 297 / 1,308 / 492。
- [x] T-06 独立复审交付范围
  - owner_stage: review。依赖 T-02–T-05。按两仓受审身份追 AC-01～04 证据并核规范增量和原义务。AC-05。
  - **AC-05 结果**：独立复审上下文（只读）对冻结提交 auto-lang `e3bcc7f8a` / auto-ui `b1453b9f` 给出「有条件通过，无阻断项」，自行重跑了语言侧 6 例、规模 4 组、Chromium 档与 3 例整页用例，计数逐项与计划一致。整改见 §9 的复审记录。
- [x] T-07 合入、沉淀与交接
  - owner_stage: merge。依赖 T-06。合入后核两仓证据有效性，交 985 W1、更新具名债务和 Design 61 的已验链接，归档并按守卫清理。AC-06。
  - **AC-06 结果**：两仓线性落地（`--ff-only`，无合并提交）：auto-lang master `ea7eba7df`，auto-ui master `00da1f27`。规范沉淀在 `docs/specs/ace-migration/m2-age.md` §12 与 `m2-autoui.md`「029 原页在受检双车道…」一节。债务：D-1135-11、D-1135-12 关闭，D-1135-14 关闭条件补齐，D-1135-13、15 补记保持开放，新增 D-1156-01～05。向 985 W1 交证的行与 Design 61 的已验链接**未在本计划内改**（985 与 Design 61 的文档属主另有在途会话，本计划的证据在本文与规范条目里可被引用）。

## 9. 复审记录

2026-11-28 stage: new | PLAN-1156 r1 | status: drafting | 0/7 | next: T-01，先核两仓当前配对与 1153/1154 的具体接缝。

`stage: goal | plan_id: PLAN-1156 | plan_revision: r1 | round: 1 | from: drafting | to: executing | status: executing | outcome: in_progress | worktree: D:/autostack/.wt/lang-1156/{auto-lang,auto-ui} | commit: auto-lang `3623ca526` / auto-ui `b9c35992`（计划分支检查点，未合入） | next: work（T-04 R5 → 固定组 → T-05）`

`stage: goal | plan_id: PLAN-1156 | plan_revision: r1 | round: 1 | from: executing | to: executing | status: executing | outcome: waiting | worktree: D:/autostack/.wt/lang-1156/{auto-lang,auto-ui} | commit: auto-lang `3623ca526` / auto-ui `b9c35992` | next: user（§10 第 1、2、3 项）`

`stage: goal | plan_id: PLAN-1156 | plan_revision: r1 | round: 5 | from: executing | to: executing | status: executing | outcome: waiting（第 3 个连续等待轮，按规程应转 blocked） | worktree: D:/autostack/.wt/lang-1156/{auto-lang,auto-ui} | commit: auto-lang `3623ca526` / auto-ui `b9c35992` | next: user（§10 第 1、2、3 项；无裁定则无新进展）`

`stage: goal | plan_id: PLAN-1156 | plan_revision: r1 | round: 6 | from: executing | to: executing | status: executing | outcome: in_progress | worktree: D:/autostack/.wt/lang-1156/{auto-lang,auto-ui} | commit: auto-lang `8e8262439` / auto-ui `fdf8f8c9`（计划分支检查点，未合入） | next: work（固定组 ace-source/ace-syntax/ace-av → 规范增量 → T-06 独立复审）`

**冻结提交（work 交接复审）**：auto-lang 计划分支 `e3bcc7f8a`（并入 master `7a5eb7b7e`）、auto-ui 计划分支 `b1453b9f`（并入 master `fae71113`）。合并后两仓上重取：`plan1156_gallery_page` 13 + `plan1156_gallery_chrome` 2（含 `AUTO_UI_ACE_WEB_E2E=1` 的 Chromium）+ `plan1135_collection_seam` 5 + `plan1154_store_helper_result` 1 = 21/21（374 s）；`plan114_widget_packages` 受影响 6/6；auto-ui-tools `collection_view_component` + `asset_browser_component` 4/4；规模计量抽 `1,000 merged` 与 `10,000 split` 两组 2/2（计数与上表一致）。语言侧 `p1156_` 4 例 + av-core `verify_budget_tier_tests` 2 例通过。固定组见「固定组收据」。

T-04（AC-03）与 T-05（AC-04）的 work 证据已齐，见 §8。本轮新增两项原页产品修复：R12（10,000 项启动时整目录 scan 超出 JSON 值预算，改为只请求目录摘要）与 R13（越出照片根的目录请求在页面入口按名拒绝）。

**PLAN-1156:r1 独立复审记录（T-06，2026-11-29）**。受审身份：auto-lang `e3bcc7f8a`、auto-ui `b1453b9f`（均已并入各自的 master）。结论：**有条件通过，无阻断项**。复审意见与处置：

| 复审意见 | 处置 |
| --- | --- |
| 两仓 master 在并入后又前进，合入前须重新并入并重取证据 | 合入时变基到最新 master（T-07），记录哈希映射 |
| AC-04「输入到帧」未计量 | 已补量（规模用例新增 `scroll_input_to_frame_ms` / `jump_input_to_frame_ms`），表已更新 |
| 规模表的数字不是冻结提交上的 | 表已换成整改后冻结提交的读数（`r2-scale-*.log`，带 `P1156_SCALE` 行） |
| Iced 13 例是进程内驾驭而非真窗，须写成具名边界 | 已改写 AC-03 结果与规范条目 |
| Chromium 步骤明细无日志可查 | 报告已折叠进 T-01 的 Chromium 条目 |
| 规模用例断言弱于结论（建索引、缓存上限、固定计数都只报告） | 已全部改为硬断言 |
| Chromium 的选择／进查看器是软步骤 | 已改为硬门槛；失败提示改为断言；End 保持报告项 |
| 默认档的 Chromium 用例空过 | 已在计划写明「默认档不充 PASS」 |
| R13 在后端未就绪时给出误导性拒绝语 | 已改为「查询未执行：相册目录未就绪」 |
| 语言侧反控的「或」关系掩盖了现状 | 已收紧并如实断言：残缺列表仍报包面通用错误（已知限制，D-1156-04） |
| 收藏夹在大目录下可能失败（推断） | 已实测：1,000 正常、10,000 失败。记 D-1156-01 |
| 预算放宽范围要明示 | 已写入 T-03 结果与 m2-age §12 |
| 格式（超长行、块未缩进） | 已修 |
| CollectionView 行缓存对原地修改元素是否触发 watch 未验证 | **未验**，记 D-1156-02（需另造宿主页，不在本次范围） |

增量复审（第二轮，独立复审上下文对新身份重跑：语言侧 6/6、规模 4/4、Chromium 1/1、整页抽 2/2）结论：**可以合入（pass）**，无待修代码项；其列出的文字修订已随合入落实。另：CollectionView 三处 `disabled: .disabled == true` 绕行已还原为直写（auto-ui `ea449a89`，D-1135-14 关闭条件补齐；接缝与组件包 10/10、auto-ui-tools 4/4）。

整改后的证据（auto-ui `70467299`、auto-lang `62fc47a71`）：`plan1156_gallery_page` 13 + `plan1156_gallery_chrome` 2（硬门槛）+ `plan1135_collection_seam` 5 + `plan1154_store_helper_result` 1 = 21/21（312 s）；`plan114_widget_packages` 受影响 6/6；auto-ui-tools 4/4；规模 4/4（硬断言）；语言侧 `p1156_` 4/4、av-core 2/2。

**合入收据 `PLAN-1156:r1`（2026-11-29）**

| 检查点 | 证据 |
| --- | --- |
| `prepared` | 复审基线 auto-lang `62fc47a71` / auto-ui `70467299`（增量复审 pass），加 auto-ui `ea449a89`（还原三处布尔直写）；规范增量 SD-01/SD-02 已在计划 worktree 提交。 |
| 变基与等价性 | 两仓计划分支变基到 master（线性历史）。auto-ui：变基后与复审提交在全部计划自有路径上逐字节相同，后 7 个提交 range-diff 全等；唯一差异是 `ace_source_prep.rs`——master 的 1153 已用另一种写法实现同一修复，变基取 master 实现，另补一行「名字与 `(` 之间允许空白」（仓内 41 个文件用 `widget 名字 (` 写法；回归例 `plan1156_list_params_paren_follows_the_widget_name` 在 master 实现上原本会红）。auto-lang 哈希映射：`3623ca526→6835f8062`、`8e8262439→5b41ba7f2`（range-diff 全等）、`62fc47a71→81dd12574`、`b892d983c→09569f308`（全等），语法钉提交与合并提交变空丢弃，补 `ea7eba7df` 保留复审过的用例文件（重复回归例已撤）。计划自有文件与复审版本的差异恰为 master 自身对这些文件的改动。 |
| 变基后重取 | 语言：`ace-syntax` PASS；`ace-source` 1186 例 1184 过、2 红（master 存量，同两例）；`ace-av` 1959 例 1944 过、15 红（master 存量，同 15 例）；`p1156_` 4/4、`verify_budget_tier_tests` 2/2。auto-ui（最终顶点 `00da1f27`）：`plan1156_gallery_page` 13 + `plan1156_gallery_chrome` 2 + `plan1135_collection_seam` 5 + `plan1154_store_helper_result` 1 = 21/21（384 s，`land3-ui-1.log`）；`plan114_widget_packages` 6/6；auto-ui-tools 4/4；规模抽 `1000 split`、`10000 merged` 2/2（计数与 T-05 表逐项相同）。语言 master 其后只进了计划文档，代码树与取证顶点 diff 为空。 |
| `landed` | auto-lang：master `4c3c7e278` → `ea7eba7df`（`--ff-only`）；auto-ui：master `d4c7a7af` → `00da1f27`（`--ff-only`）。两仓 wt-guard 均 clean。 |
| `canonical_verified` | master 上 `docs/specs/ace-migration/m2-age.md` blob `d630aba6534730c6`、`m2-autoui.md` blob `7d23007d0d88bcb9`，与工作区一致，均含 PLAN-1156 条目。 |
| 主检出冒烟 | auto-lang：`p1156_` 4/4、av-core 2/2 通过。auto-ui 的 UI 测试在主检出**未跑成**：主检出没有受检桌面 provider 的准备件（`prepared Rust provider missing or stale at D:utostackuto-ui	argetce-node-desktop\out`），不在合入收尾时触发该冷准备构建；以树一致性立据（主检出 master 即最后取证的提交）。 |
| `archived` | 见下方归档记录。 |
| `cleaned` | 见下方清理记录。 |

**落地阶段登记的间歇失败（D-1156-05）**：`p1156_the_original_gallery_filters_by_search_text` 在整跑里间歇红（约 9 次整跑红 3 次；机器繁忙时更多），现象是搜索首窗到达后网格不请求可见区间。曾尝试三种用例侧驱动（等事件队列静默、按页面契约等放弃后重查、等采纳状态而非新区间请求）都没能消除，已全部撤回，未入库；用例保持复审通过时的写法。未定因，不算通过，详见债务表。


## 10. 待澄清事项

D-1135-11 的阻断层与有效预算已由 T-01/T-03 实测定因（预算路由），见 §8/§9 记录。D-1135-15 仍按独立后续处理。

**等待用户裁定（2026-11-28，work 第 1 轮）**

**用户裁定（2026-11-29）**：`1b、2 由 1154 合入、3ii`。

- 第 1 项选 **(b)**：原整页产品用例作为显式集成档，单独计时并报告，不受日例 ≤10 s 约束；仍须逐例给出实测耗时。
- 第 2 项：D-1135-14 根因修复（resolver 对只读槽标量读包 `OwnedClone`）由 **PLAN-1154** 合入。**已落实（2026-11-29）**：1154 已归档合入，并一并带走了包面 `try/catch` 语法改动；1156 把 master 并入计划分支（auto-lang `e3bcc7f8a`），`resolve.rs` 与语法文件相对 master 零差异，1156 自己的重复回归例已撤。
- 第 3 项选 **(ii)**：改官方 CollectionView 的绑定构造（`packages/collection-view`），不每帧逐卡用字符串拼 JSON 绑定；标准库 `json_escape` 保持冻结不动。目标是让 `p1156_the_original_gallery_reads_a_window_further_down` 稳定通过。


1. **原整页用例与「新用例 ≤10 s」规则冲突。** 首个原 029 整页用例 `p1156_the_original_gallery_reads_its_first_window_in_process` 实测 16.3 s，其中页面装载编译约 14–18 s（原页的大 handler 内联后逐个过验证器，每次装载都重付）。2026-11-14 裁定要求新增用例含准备 ≤10.000 s，且不允许用 ignore/降档/记债务来豁免。T-04/T-05 要求的恰恰是原整页用例。可选处置：
   - (a) 本计划内先降低原页装载成本（定位验证器耗时主项并优化），再做其余用例；
   - (b) 用户对「原整页产品用例」另作裁定（例如允许它作为显式的集成/产品档，单独计时并报告）；
   - (c) 把整页交互与规模验收改为本计划的显式手工/产品入口证据（命令 + 退出码 + 分段计时写进计划），不新增日例。
   在裁定前，整页用例不充 PASS，work 不交接 review。

2. **D-1135-14 的唯一写入方。** 本计划已在 auto-lang 修复其根因（resolver 对只读槽标量读一律包 `OwnedClone`）并带回归例；PLAN-1154 的会话正在 auto-ui 上跑 `plan1154_dump_029_use_rejec…`。需要确认由谁合入这一根因修复，避免两边各交一份。

3. **T-04 的 R6 怎么修。** 每事件约 100–150 ms 的根因是「官方 CollectionView 每帧逐卡用字符串拼 JSON 绑定」乘「冻结的标准库 `json_escape` 逐字符拼接」（证据见 §9 的 T-04 记录 R6）。可选：(i) 解冻并优化标准库 `json_escape`；(ii) 改官方 CollectionView 的绑定构造；(iii) 两项都做。不裁定则 T-04 的滚动、跳页等交互在受检 Iced 车道上时成时败，无法稳定验收。

4. **设计选择请复审确认（不阻塞继续施工）。** 窗口化模式下 AssetBrowser 的 `records`：受检 AV 车道上定型记录不是动态对象（运行期也取不到字段名，无法转换），本计划把 029 `GalWinPublish` 改成按 AssetBrowser 的 r2 合同发布窗口内行的对象字面量（只转换窗口内的行）。若希望改为语言层的「定型记录可作动态对象读」，需要另立合同。

5. **具名边界（R13，交复审记为债务候选）。** 受检桌面子车道上，后端的 HTTP 失败（如 400）在 `Http.post_json`/`get_json` 处是一个不进 `catch` 的语言层 `Error`，处理器就地中断、其后的页面逻辑不再执行（`av.rs` 的注释表明 get-json 的解析失败本就按「具名 Error、不进 catch」处理）。R13 只让页面不发出会被拒的目录读；窗口、邻居、缩略图读取若被服务拒绝，仍会中断处理器。可选后续：(a) 在页面加「发出后无应答」的看门狗（本轮试过一版，因其前提对 R13 不成立已撤回，未验证）；(b) 另立合同明确 HTTP 失败的可捕获性。T-04 的失败重试用例走的是请求门（传输失败），覆盖不到这一条。

6. **既有问题（非本计划引入，交复审登记）。** master 上 `ace-source` 有两例存量红（`packages_reject_private_access_const_assign_store_export_and_templates`、`age_package_legacy_list_default_types_match_their_elements`），`ace-av` 的 `c_provider_1125` 与 `py_lane_probe_1094` 两组 15 例因 provider 准备件缺席而红。本计划不修、不充 PASS，合入后这两组的红不因 1156 改变。

**归档记录（2026-11-29）**：`completion_kind: delivered`。7/7 任务完成，AC-01～AC-06 逐项结果见 §8。位置 `docs/plans/archive/1156-age-029-checked-gallery-dual-lane.md`。未闭的具名事项在债务表：D-1156-01～05，D-1135-13、15（及 16、17 未动）。

**清理记录（2026-11-29）**：移除前对组内四个 worktree 逐一跑 `wt-guard.ps1`，均 clean，且均无未落地提交、无未提交改动；随后 `git worktree remove` auto-ui、auto-lang 及分组脚本补的 auto-web、auto-down（均 detached），删除分支 `plan-1156-dev`（auto-ui `00da1f27`、auto-lang `ea7eba7df`，已在各自 master 上），删除组目录 `D:/autostack/.wt/lang-1156`。构建中间产物随 worktree 删除，未回收。收尾路径对账：本计划的全部输出都在 `D:/autostack/plan-artifacts/plan-1156/`（26,380 个文件、33,432,861,492 字节，含两个外置 debug target 与各轮日志），已整目录删除；系统临时目录下用过的 Chromium 夹具目录与重放脚本均由用例自删；没有其他盘符或散落目录。无具名持有。登记表 `.retention/policy.json` 已记 `deleted-at-merge`。批量回归：计划号 1156 非 10 的倍数，未达成具名里程碑，不触发。
