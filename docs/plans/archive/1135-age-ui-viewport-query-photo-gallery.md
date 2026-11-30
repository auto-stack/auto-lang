---
plan_id: PLAN-1135
status: archived
feature_name: AGE 视口驱动后端查询（029 相册）
author: [codex]
created_at: 2026-11-24
updated_at: 2026-11-28

plan_revision: 3
supersedes_spec_components: [docs/specs/auto-media-core/project.md]
new_spec_components: []
touched_goals: [GOAL-002, GOAL-007]

affects: [auto-media-core, ace-migration, stdlib]
current_step: 0
total_steps: 6
---

# PLAN-1135 · AGE 视口驱动后端查询（029 相册）

## 0. 变更摘要

r2 待执行。接续已交付的 [PLAN-1134](archive/1134-age-ui-suspendable-events-and-api.md)，在原 029 相册交付 [Design 61 §4](../design/61-age-ui-async-and-viewport-query.md) 的按需查询。首期范围是当前授权目录中相册条目的服务端窗口查询，以及其在真实 Iced 和浏览器视口中的消费。

r2 依 §9 草案复审 F1135-01～04 修订 §4～6、§8、§10：补组件接缝（页逻辑长度、绝对位置、占位、窗口缓存与窗外资源的读取归属）、冻结远小于页大小的真实视口输入、定义快照版本的唯一提交点与迟到窗口的命运、改用 PLAN-126 的已交付基线。§1 目标不变；§7 的 AC-02、AC-03、AC-04 按复审要求写细判据，阈值 64/2/192 不变。

### 2026-11-28 r3 · 029 整页具名延后，窗口查询按已验范围交付

采用方案 1。F-02 对应原 029 整页受检验收，随 [D-1135-11 和 D-1135-12](../KNOWN-DEBT-AND-RISKS.md) 交 AutoLang AV 所有权分析/ACE 内联与 AGE 包面解析属主。整页 V-02、V-03 的 029 产品回归及 V-04 的产品计量保留为具名未验。两个属主交付后，用原 029（含原 Unicode 文案）在受检 AV/Iced 与 A2Vue/Chromium 重跑原判据，并跟进随后暴露的装载问题。独立登记 A2Vue 键盘导航 D-1135-15，由 AutoUI 的 A2Vue/CollectionView 属主接续，用真实浏览器验证 End/Home、方向键、越窗请求及焦点恢复。Iced 的原键盘断言继续执行。

1135 仍为 `executing / needs_fix`。本批交付范围是服务、数据源、真实组件和已运行的受检拓扑。AC-02～04 的当前可验部分完整复核，原始产品条款的结果表逐项保留，移交项标为具名延后或阻塞。正式规范的支持声明以通过的切片和实际车道为准，029 受检整页和 A2Vue 键盘导航待后继实测。

- **F-05**。两种拓扑用确定性延迟夹具实证同实例 A 已发出、B 先返回并被接纳、A 再返回且零发布。断言实际请求/送达顺序及版本、总数、窗口和相关状态。另验卸载时已有实际在途请求，卸载后的回包不发布，旧请求与资源按合同结算。对 V-03 的真实读取失败及重试复用身份匹配的原证，缺证时在同一夹具补一次失败、重试和无关窗口保留。
- **F-06**。在延迟夹具和长页轨迹上分别断言有效在途峰值 ≤2、每实例缓存峰值 ≤192（含钉住项）。观测第三个请求进入时的实际排队、合并或拒绝，并区分有效请求和已失效的旧回包。按 §6 原条款核可复验的分量，包括热读行数、传输、驻留和构建。整页规模与输入到帧的产品对照随 F-02 移交。
- **V-06 与复审**。逐项确认单次 100 项需求分两段各 ≤64、累计走查 300 项后的逐出、选择/预览与旧绑定拒绝，以及默认 prop 兼容，缺证补测。保留逐例 ≤10 s 的门槛。后续以两仓冻结提交和原始输出重做 T-05，核 F-07 排障输出及规范范围。终审通过后进入 T-06。

## 1. 目标

- 保留相册页码、筛选、排序、目录导航和资源选择，实现目录结果由后端有序范围提供，视口只消费需要的项。
- 首屏、同页滚动和跳页通过生成的异步客户端取有界结果。支持失效、取消、重试和旧回复隔离，稳定资源 ID 贯穿查询、预览和选择。
- 在真实 029 计量冷索引、热查询、传输、前端驻留和构建。比较固定视口下的 1,000 与 10,000 项。保留收藏数据的现有持久化与跨目录访问语义。本期以目录视图为规模验收场景。

**非目标**。通用 tag/游标协议、TreeView/地图/Graph 的按需读取、收藏夹的服务端查询（见 §10 D-1135-1 的默认取向）、变高行、旧 VM 车道的窗口化。

## 2. 架构方案

原 AssetBrowser 保留业务查询与页码交互。CollectionView 按可见网格行和列数得到页内半开条目区间并上行；应用数据源在当前页内按该范围调用生成的异步客户端。029 的 `api.at` 声明类型化有序范围查询，由 PLAN-1134 交付的客户端调用。进程内适配器和 HTTP 路由进入同一授权相册查询服务。缩略图和原图继续使用已有按 ID 访问入口。

## 3. 技术栈

Auto `app.at`、`asset-browser`/`collection-view` 包、受检 ACE/AV 与 Iced、受检 A2Vue 和 Chrome，Rust 媒体索引及 AutoUI 服务装配。AutoUI 持相册、视口组件、原生照片路由及实际部署接线；`api.at` 的类型合同与媒体核心规范归 AutoLang。产品矩阵为 AV/Iced merged 与 A2Vue split，服务定向用例对拍两个适配器。

## 4. 需求分析与背景调查

### r2 证据基面（2026-11-27，读码未执行）

身份为 AutoLang `8a61741ae`（master）、AutoUI `882df947a`（master，含 PLAN-1134 合入）、AutoWeb `0cfc7c78`。下列「已观察」是源码事实，尚无运行验收；「待证实」由 T-01 实测。基面取代 r1 的 `3cca8d35`/`13ebba61`。

- **PLAN-1134 交付物（已观察，[归档件](archive/1134-age-ui-suspendable-events-and-api.md)）**。两仓均已合入 master（auto-lang `5d95c0c9b` / auto-ui `882df947`）。`ace_back_api::write_binding` 对返回 `T`、`~T` 的普通端点一律生成单层 `~T` UI 客户端，支持 float、标量与记录列表、嵌套记录，以及**记录形参的结构化请求体**（用例原文即 `query_window(Query { start: 0, limit: 10 }).await`）。merged 走进程内 `native_json` → `route_request`，split 走真实回环 TCP，拓扑由 `in_process_requests` / `loopback_requests` 两个执行边界计数区分。r1 要求的「结构化请求和返回值」已具备。
- **PLAN-1134 交下的具名局限（已观察）**，直接约束本计划：
  1. 包车道每实例一个 owner，事件串行；在途期间后到事件入队（上限 16，超出 `Overloaded`），不按消息合并。同一实例能否同时有两个 HTTP 在途**待证实**（G-1135-01）。
  2. 包车道无 `stale` 终态；「本事件也写了」用运行时判据，同值写入不报 `Conflict`（D-1134-06）。
  3. **服务拒绝在包车道是宿主级错误，`try/catch` 收不下**（D-1134-08，OPEN）。影响本计划的「读取失败只影响对应窗口、可重试」。
  4. 受检 A2Vue 产物在 Chromium 里对 025 有 `double free on Str#1779`（D-1134-02，OPEN，owner AutoUI 生成侧）。029 在当前 master 上的受检 A2Vue 是否同病**待证实**（G-1135-04）。
- **AssetBrowser（已观察，[asset_browser.at](../../../auto-ui/packages/asset-browser/asset_browser.at)）**。`records` 即当前页：`ab_check_records` 在每次 Tick 全量校验，`ab_find_index` 线性查找，`CollectionView` 的 `disabled` 含 `.loading`，加载期间整片格子不可操作。选择与预览都要求目标在 `records` 内（`CollectionSelect`/`CardPreview`）。
- **CollectionView（已观察，[collection_view.at](../../../auto-ui/packages/collection-view/collection_view.at)）**。布局与 Home/End/方向键全部按已传入 `items` 的长度（`cv_move`、`cv_last`）。网格列数由 `grid-cols-1 sm:grid-cols-2 lg:grid-cols-3` 的响应式断点决定，组件只从 `"widget:context"` 得到实例 token 与窗口宽，**没有滚动位置或可见区间的来源**。卡片缩略图固定 `h-24`。
- **029 应用面（已观察，[app.at](../../../auto-ui/examples/ui/029-photo-gallery/src/front/app.at)）**。`ReloadDir` 经 `Http.get_json("/api/photos/scan?dir=…")` 取整个目录；`GalApply` 在前端做选择排序式过滤排序与整页切片；`GalSel`、`ToggleFav`、`OpenPhoto` 都在全量 `.photos`/`.fav_records` 里线性定位；查看器的上一张/下一张依赖全量 `view_ids`。默认页大小 50（`qf_pageSize`）。`src/back/api.at` 只有一个返回空列表的 `status()`。
- **原生照片路由（已观察，[back_proxy.rs](../../../auto-ui/crates/auto-ui-runtime/src/back_proxy.rs)）**。`NativePhotoApp { app_id, photo_root }` 登记，`try_native_photos` 直答 `/api/photos/scan`（每次请求都重新 `list_directory`）、`thumb/:id`、`full/:id`，授权根取自 `resolve_root(photo_root)`。scan 返回的 `id` 是 `photo_service` 的 token，`sort_key` 是 mtime。
- **VList（已观察，[规范](../../../auto-ui/docs/specs/runtime/virtualized-list-rendering.md)）**。PLAN-126 已归档，交付提交 `8e31cd0e` 是 AutoUI master 的祖先（r1 引用的工作树 `fbabf41d` 经 rebase 后为 `a63fe761`，不再引用）。范围是 Windows VM/Iced、固定行高、纵向；规范明确排除远程按需取数，且 **Vue 生成器不消费窗口化**。可复用的是几何台账、`visible_range`（半开区间、两侧各 2 行 overscan）与计数口径 `virtual_list::{counters, build_counters}`，不是数据接缝。
- **规范现状**。媒体核心见 [auto-media-core](../specs/auto-media-core/project.md)，AssetBrowser 与 VList 规范均已存在，SD-02、SD-03 均为 `modify`。

### 授权（r2）

- `/goal 继续完成计划1135`（2026-11-27）授权整链：在计划工作树内实施（含创建）、独立复审、约定范围内的有界修复、合入与清理。不授权变更目标、验收阈值、兼容承诺、仓集或预算。
- 仓集为 AutoLang 与 AutoUI，AutoWeb 只读。AutoUI 对它是写死的 path 依赖，组内需要一个 detached 的只读 AutoWeb 工作树。AutoLang 侧若无代码改面则不建代码工作树，SD-01 在 merge 时直接落 master（PLAN-1134 先例）；是否有改面由 T-01 判定。
- 草案复审要求的 r2 修订（视口输入远小于 50、快照规则、组件接缝）按目标授权进入执行，这是本会话对 `/goal` 的解读，用户未逐项确认。§10 的 D-1135-1 取默认取向先行，T-01 给出数据后可改。
- 拟用 `D:/autostack/.wt/lang-1135/{auto-lang,auto-ui}`，每仓 `plan-1135-dev`。材料目录 `D:/autostack/plan-artifacts/plan-1135/`，开工即建并登记 owner、用途与在途状态。

### T-01 决策物（2026-11-27，AutoLang `8a61741ae` / AutoUI `882df947` / AutoWeb `5d97406`）

工作组 `D:/autostack/.wt/lang-1135/{auto-lang,auto-ui,auto-web,auto-down}`，四树 clean。下表的「读码」是源码事实，「实测」是本计划的运行结果。

| 接点 | 结论 | 对设计的后果 |
|---|---|---|
| G-1135-01 同实例并发 | **读码**：`ace_package_bridge/live.rs::run_owner` 用 `parked: Vec` 管挂起事件，同实例多个事件可各自挂在 HTTP 上，owner 全程复用同一个 provider；事件本身串行执行段。 | 有效在途 ≤2 由应用数据源约束，宿主不代为限制。运行验证归 V-03。 |
| G-1135-02 照片臂可达性 | **读码**，三处都够不到：(a) merged 的 `native_json` 把请求拼成 `/apps/file-session-<nonce>/api/…`，而 `route_request` 对 `file-session-` 键整体跳过 `route_shared_resource`，请求落到执行 `api.at` 的 VM 会话；(b) split 的夹具与启动器都以 `checked-desktop` 为键起代理，`native_photos` 为空；(c) 产品启动器只在入口有兄弟 `.at` 单元时才准备拓扑，029 的 `src/front` 只有 `app.at`，走单源入口，不挂后端会话。 | r2「merged 与 split 同一条 `route_request` 路径到达原生照片臂」不成立。T-02 须把查询服务同时接进进程内会话与 split 的受检会话键；T-03 须给单源入口挂会话。 |
| G-1135-03 失败可观察性 | **读码**：`HttpFailure::Request` 在 `av.rs:4923` 交给源级 catch，`Rejected` 是宿主级错误。merged 的 `native_json` 失败一律映射成 `Rejected`；split 的 `plain_http_request` 对连接失败与非 2xx 返回 `Request`。PLAN-117 的 R117-AV-02 另记过 029 的 scan 收到 503 时 `try/catch` 没有提交 `load_error`。 | 设计不依赖 catch：具名终态走业务值；重试由数据源的「窗口未填充超时重发」承担，两拓扑同一机制，catch 可用时只作即时重试。V-03 实测。 |
| G-1135-04 029 基线 | **实测，两条受检车道都红**。Iced：`--source` 退出 4，`verify.type-mismatch: asset_browser::asset_browser:103:31: owned clone requires the same owned source and result type`（`disabled: .locked`）；`--project` 退出 4，`source.syntax: expected fn, found widget`。A2Vue：既有用例 `plan124_ace_vue_routes::ace_project_uses_the_checked_package_for_the_original_photo_gallery` 红，`source.age.widget-context: module collection_view::collection_view: widget:context must bind one handler that stores the str token and int width in model fields`。归属见 §10 D-1135-3。 | AV/Iced 腿与 A2Vue 腿的产品验证都没有基线，T-03/T-04 的实窗部分待 D-1135-3。 |
| G-1135-05 Iced 视口 | **读码**：受检包车道有自己的投影器 `package_view.rs`，不经 `aura_view_builder`，VList 的认领、作用域与探针都不适用，`overflow-auto` 得到的 `View::Scrollable` 带 `measure_key: None`。列数可由 `rederive_layout` 从样式得到（断点按窗口宽，sm 640 / lg 1024），Vue 侧 Tailwind 同为视口断点，两端一致。卡片高度无处测量。宿主可经 `NodeDesktopBridge::dispatch_event` 派发，但受检车道没有 bind 键到 handler 的映射，`"widget:context"` 的识别与载荷写死在 ace-av。 | 视口接缝是全新代码，不复用 VList 数据路径。设计修订见下。 |
| G-1135-06 Vue 视口 | **读码**：受检 A2Vue 的 `checked_widget_view.js` 没有任何 scroll/resize 监听，DOM 事件是封闭白名单；`widget:context` 只在实例初始化与每次派发前重放，宽度取 `window.innerWidth`。旧 Vue 生成道没有宿主注入 API，只有 `scroll` 部件的 `onscroll` 约定。 | 浏览器腿按计划走受检 A2Vue；旧 Vue 道不在本期矩阵。新绑定的识别在 auto-lang ace-core。 |

**设计修订（T-03 入口）**，取代 §5「组件接缝」里「视口来源」一条：

- **窗口化由数据承担**。`itemCount ≥ 0` 时 CollectionView 渲染整页长度的网格：已载入位置是真卡片，其余是占位卡。滚动范围由真实布局给出，不需要行高，也不动 PLAN-126 已交付的合同。
- **区间由宿主算好再交给组件**。新绑定 `"widget:viewport"`，载荷是 `str`（`{"start":s,"end":e}`，页内半开区间，含缓冲）。Iced 受检车道给滚动容器与网格登记可测 id，步进时读滚动偏移、视口高与首卡的布局矩形得到节距与列数；Vue 受检车道对带 `overflow-auto` 的容器挂 scroll 监听与 `ResizeObserver`，用 `getBoundingClientRect` 与 `gridTemplateColumns`。
- 旧 VM 车道的 029 基线**尚未测**。受检 A2Vue 的 029 生成基线已测，红，见上表 G-1135-04。

**停止条件判定**。1 未触发（具名终态走业务值加超时重发，不依赖 catch；A2Vue 的 029 未测）。2 未触发（同上）。3 未触发（受检车道不走 VList）。4、5 未触发。基线红不在原列，作为 D-1135-3 提请裁定。T-01 余项为 G-1135-04 与旧 VM/A2Vue 基线。

**T-03 入口（2026-11-27，S1 之后补实的接点事实，读码）**。

- **车道判别**。受检编译器原生折叠 `Env.track()`：与 `"ace"` 的比较在编译期定值，非活动分支整段标为不检查（`age_component.rs::checked_guard`）；旧 VM 得 `"vm"`，Vue 生成道折叠成 `"vue"`。D-1135-4 ① 的双路径用这一个判别式。
- **S1 已交付**（auto-lang `3687af61f`）。`"widget:viewport"` 绑定被识别：恰好一行、指向已声明的 handler、载荷为单个 `str`，否则具名拒 `source.age.widget-viewport`；handler 名经 `AgeWidgetRuntimeComponent::viewport_handler` 与 `ChildInstance::viewport_handler` 交给宿主（消息名，不带点）。用例 `core/tests/cases/plan1135_viewport_binding.rs` 3 例。
- **S2 的三个事实，决定宿主协议**：
  1. 组合帧是扁平的（`WidgetViewItem` 只有 Text/Element/Timer），没有子实例边界，宿主认不出哪个滚动容器属于声明了视口绑定的子件。
  2. 受检投影器 `package_view.rs` 不把 `.at` 元素的 `id` 转成 iced Id，宿主要自己指派。
  3. 子件消息按位置派发（`WidgetSession::dispatch_child(position, …)`，即 `ChildInstance::position`）；子件的 context token 目前只在它声明了 `widget:context` 时才签发（`children.rs:928`），`ChildInstance` 也不带 token。
- **S2 前置实测（auto-ui `35da2ade`，`plan1135_viewport_seam`，0.26 s × 3 轮）**：
  1. 作者写的 `id:`（含表达式）与 `style:` 原样进入组合帧的 `WidgetElement.properties`。
  2. 子件的挂载 token **只在根组件也声明了 `widget:context` 时才有值**；根不声明时为空，子件收到事件后也仍为空。029 的 App 根不声明，所以「用 token 拼滚动容器 id」在真实应用里靠不住。
  3. view 里的 `for` 循环（`for row in .rows { … }`）不被这个受检包面接受（`missing checked child view`），静态子元素可以。
  4. 子实例的 `position` 就是它在组合帧里从根算起的元素下标路径（`children.rs::items` 递归时与挂载路径共用同一个栈）。
- **据此简化的 S2 协议**（取代上一版，不改 ace-av，不依赖 token 与 id 约定）：宿主对每个带 `viewport_handler` 的已挂载子件，按 `ChildInstance::position` 走到它的宿主元素，取其下第一个样式含 `overflow-auto`/`overflow-y-auto` 的元素为滚动容器；给它与它内容的前几格指派 iced Id；步进时用 iced 操作读偏移、视口高与格子矩形，算出页内半开区间，变化时经宿主事件通道把 `{"start","end"}` 派给该位置的 handler。
- **S2 动手前的读码结论（2026-11-27，未写实现）**：
  - 滚动容器可以拿到确定的 iced Id：渲染器给 scrollable 的 Id 取 `controller` 名派生的 `scroll_ctl_<name>`（`style_widgets.rs` 的 `controller_widget_id.or(widget_id)`），所以投影器在 `View::Scrollable.controller` 上放一个按 position 命名的名字即可，现有的 `ScrollStateReader` 操作就能读回它的偏移、视口高与内容高。要核实：没人登记这个 controller 时是否有副作用。
  - **格子矩形还没有取法**。`container(id, bounds)` 钩子只对带显式 Id 的容器给 id，普通格子没有；`View::FocusTarget` 能带 Id，但它的 `operate` 只在聚焦或 `programmatic` 时才调 `custom` 钩子，且它本身是可聚焦控件，包在格子外会改焦点行为；`View::VirtualMark` 能带 Id 但会被 VList 的探针当成构建带解析。候选方向：给前几格包一层零布局、带 Id、不参与焦点的标记容器（新增一个 View 变体），或让组件在约定属性里声明卡片高度与列数、宿主不量格子。后者简单但把布局常数交给作者，前者要动渲染器。
  - 派发入口已有：`dispatch_checked_inner(index, node, instance = position, message, args, …)` 同时覆盖有 owner 线程（HTTP 在途）与没有两条路径，宿主不必自己处理 owner。
- **取舍（本会话判断，已向用户提问两次未获答复，非裁定）**：格子几何走「作者声明几何」。声明了视口绑定的组件在自己的滚动容器上写三个属性：`row-height`（每行像素高，必填）、`viewport-cols`（每行条目数，缺省 1）、`list-top`（内容顶到第一行的像素，缺省 0）。理由：改动小、不动渲染器；受检车道量不到普通格子的矩形。第二个消费者出现时再评估带 Id 的标记容器。
- **S2 已交付**（auto-ui `58d26bb9`）：
  - 帧带 `viewports`（位置、节点、handler）；投影器按位置走到子件宿主元素，取其下第一个 `overflow-auto`/`overflow-y-auto` 元素为滚动容器，读三个属性，用 `ScrollControllerBinding` 给它命名 `p1135v-<位置>`（iced Id 即 `scroll_ctl_p1135v-<位置>`）。
  - 读回挂在受检窗口实际走的 tick 包装器上（`TickWrap::update`，`Tick`/`BackendWake` 之后推一次 `ScrollStateReader` 操作，结果经 `ViewportMeasured` 回来）。原先放在宿主 update 闭包尾部的写法不生效：受检窗口的 tick 不经过那段。
  - 区间：触及视口的每一行都算在内，两端夹到内容范围；载荷 `{"start","end","offset","viewportH","contentH"}`，只在变化时派发。
  - 派发走子件事件路径（`dispatch_checked_inner`，实例有 owner 线程时入它的队列），派发后把新帧发布到宿主会话。
  - `AUTO_UI_P1135_DIAG=1` 打开逐环诊断。
- **S2 的验证与边界**：
  - 单元：`plan1135_visible_range_*` 2 例（含 NaN/零几何拒绝）。
  - 集成 `plan1135_viewport_seam` 2 例：帧里出现视口目标并保留作者属性；宿主派发后子件视图显示收到的区间，错误位置与 handler 被拒。
  - 真窗（窗口夹具 + 合成包，`plan-artifacts/plan-1135/t01/seam/`）：渲染器量到 `scroll_ctl_p1135v-0`，算出 `0..6`（视口 196 px、行高 100、3 列），子件显示 `vp:{"start":0,"end":6,…}`，`errors=[]`。
  - 回归：`plan114_widget_packages`、`plan1134_{package_owner,event_ledger,wake}`、`plan1135_photo_window`、`plan117_t01_probe` 合计 80 例 77 过，3 条红是 PLAN-1134 记录并在纯 master 上验证过的既有红（两条 `desktop_package_*`、`p107_chart_builder_*`）；lib 里 vlist/virtual_list/scrollable/plan126/back_proxy/plan1135 共 57 例全过。
  - **未覆盖**：真窗里没有滚动脚本，滚动后的区间只有单元测试覆盖；窗口尺寸变化、列数随窗口宽变化没有实测；真窗这一段没有自动化用例（现有夹具不进日常门）。
- **S3 已交付**（auto-ui `c2ca89de`）：
  - CollectionView 新增可选 prop `itemCount`（页逻辑长度，缺省 -1 即关闭）与 `itemOffset`（已载入窗口在页内的起点，缺省 0）；声明 `"widget:viewport" -> .Viewport`；滚动容器写 `row-height`（网格 132、列表 44）与 `list-top: "8"`，不写 `viewport-cols`，由宿主按窗口宽推导（640/1024 两个断点，与 Tailwind `sm`/`lg` 一致）。
  - 窗口化时在已载入条目前后画占位卡（`cv_slots`），滚动高度即页逻辑长度；空态文案只在非窗口化时显示。
  - 收到区间后，若已载入窗口不覆盖「可见范围两侧各加 6 项」，发 `"rangeRequested"`，载荷 `{instanceToken, scopeId, baseRevision, start, end, itemCount}`，同一范围只发一次。
  - 键盘：Home/End 到页逻辑首尾，方向键按列数步进；目标位置未载入则请求它附近的一窗，到达后把焦点落到该项（`WindowFocus`）。
  - AssetBrowser 透传两个 prop 并上行 `rangeRequested`；窗口化时 `loading` 不再整体禁用格子。`CollectionRange` 按实例、查询 id 与修订校验后原样上行。AssetPicker 收下这条事件但不外发（对话框形态不走窗口化）。
  - 缺省（`itemCount < 0`）时走原路径 `Move_legacy`，没有占位卡、不发范围请求。
- **S3 实现中撞到的三条受检面规则**（都写进了组件注释）：
  1. 对外消息必须有消费者：新增的 `rangeRequested` 要求每个挂载点都接，否则 `source.age.handler-outbound` 拒绝整个包。
  2. 被调 handler 会被内联进调用方，而只有「自己直接发送」的 handler 才有外发权；所以范围请求必须写在 `.Viewport` 和 `.Move` 本身里，不能放在辅助 handler 里。
  3. watch 体没有外发权。所以 watch 只重置状态，「窗口到达后重新评估」由宿主承担——这一点宿主侧**还没实现**（见下）。
- **S3 的验证与边界**：
  - 生成门：`asset_browser_component` 与 `collection_view_component` 共 4/4 过（两个生成器都能编译改后的包）。
  - 旧 VM 车道真窗产品门 `verify_collection_view.py --backend native --consumer demo`：pass，9.5 s（会话 2 个、过期动作被拒、关闭后端点不可达）。
  - **`verify_asset_picker.py --backend native` 未能运行**（`not_run`，211 s）：它要在示例目录里现编生成的 Rust 后端，依赖解析同时看到主检出的 `auto-web` 与本组的 `auto-lang`，两份 `auto-web-contract` 的 `links` 冲突。这是从工作组里跑这条腿的环境限制；所以 AssetBrowser 在旧 VM 车道的缺省行为只有生成门覆盖，没有运行时证据。
  - **真实 CollectionView 在受检车道装不进去，且是 master 既有**：合成工程挂真实包，停在 `collection_view.at:52:74` 的 owned clone；换回 master 版同一文件停在 `:37:74`，是同一条语句（`disabled: .disabled`），只是行号后移。`asset-picker` 示例在 master 版包文件下同样装不进（`expected fn, found widget`）。属于 D-1135-3 那一族，所以 S3 在受检车道上没有端到端证据。
  - **未覆盖**：窗口化模式的运行时行为（占位卡、范围请求、键盘越窗、逐出后的选中）没有任何车道跑过；宿主的「帧变化后重投区间」未实现。
- **S3 余项已交付**（auto-ui `ffd39333`）：宿主在区间变化**或子件帧修订号变化**时重投，并记下派发后的修订号，所以重投不会自己触发自己。为此给桥加了两个入口：`publish_viewport_targets`（登记一帧的视口目标；投影器每帧都会调）与 `deliver_viewport_geometry`（投递一次读回；tick 包装器与无窗口测试共用）。
  - 用例 `plan1135_geometry_readback_reaches_the_child_and_repeats_only_on_change`：登记 → 读回 → 子件收到 `0..9`；同几何、帧不变时不重投（事件数仍为 1）；另一事件改了帧后重投（事件数 2）；滚动到 500 px 后立即收到 `start:15`（事件数 3）。三轮稳定。
  - 写用例时暴露并修掉一处真实缺口：目标登记原先只发生在投影器建视图时，无窗口路径下读回无人可投。
- **仍然做不到的**：窗口化模式的真实 CollectionView 在受检 Iced 车道跑不起来——卡在 master 既有的 owned clone（见上），不是接缝的问题；旧 VM 车道又没有区间投递。所以「占位卡、`rangeRequested`、键盘越窗」的运行时证据目前**两条车道都没有**，要等 D-1135-3 的上游修复（受检车道）或 S4 之后另找办法（A2Vue 车道）。
- **S4 已交付**（auto-ui `9f3750e6`）：受检 A2Vue 车道的宿主侧。
  - 生成器把 `viewportHandler` 交给浏览器运行时；该 handler 与 context 一样不可挂起，只有宿主能投递。
  - 运行时给声明了视口绑定的组件的滚动容器挂 scroll 监听与 `ResizeObserver`，读偏移、视口高、内容高与行高算出区间，经与 Iced 相同的子件事件通道派发；帧变化后重投（记下派发产生的帧，防自激）。
  - 列数：组件不写 `viewport-cols` 时按窗口宽推导（640/1024），与网格的 Tailwind 断点同源。
  - **页面长度**：滚动容器新增 `item-count`，宿主据此夹住区间。没有它，部分装载的页面会按内容高度多算一行（真实 Chromium 里投递过 `[75,105)`，而页只有 100 项）。Iced 宿主同步加了这条。
- **S4 的真实浏览器证据**（`plan1135_viewport_chrome::plan1135_windowed_page_runs_in_chromium`，`AUTO_UI_ACE_WEB_E2E=1`，Chromium headless，三轮 1.5–2.1 s 全过）。页面是一个按 CollectionView 同一协议写的替身（见下面「为什么不是真实组件」）：
  | 步骤 | 网格实际列数 | 投递的区间 | 请求 | 页面 |
  |---|---|---|---|---|
  | 首屏 1400 px | 3 | `[0,27)` | `[0,33)` | 33 张卡片 + 67 张占位卡 = 100 |
  | 焦点在首项按 End | 3 | `[75,100)`（滚动到 2596 px 后） | 先 `[94,100)`，焦点落到 `item-99` 带动视口后 `[69,100)` | 31 + 69 |
  | 缩到 500 px | 1 | `[88,97)`（滚动位置 8896 px 保持） | `[69,100)` 已覆盖，不重复请求 | 31 + 69 |
  | 放回 1400 px、滚回顶部 | 3 | `[0,27)` | `[0,33)` | 33 + 67 |
  判据：投递的区间与网格实际列数一致，且等于触及视口的各行 × 列数；已装载的窗口覆盖它加 6 项余量；卡片数与占位卡数对得上页长度。无 page error。
  - 夹具自带一份只覆盖所用工具类的手写样式（断点与值同 Tailwind）；没有跑真实的 Tailwind 构建。
- **替身上验证出、已修回真实 CollectionView 的三处**（同在 `9f3750e6`）：
  1. **请求翻转**：按 End 请求页尾 → 装载 → 帧变化触发重投 → 组件发现可见范围（仍在顶部）未覆盖 → 又请求顶部，页尾请求被顶掉。修法：键盘请求发出时记下当时的区间，在视口确实移动之前不再发视口驱动的请求。
  2. **焦点落位时机**：在 watch 触发的那一帧里请求聚焦，运行时的焦点目标登记被判成重复而静默跳过。修法：改在下一次区间投递时聚焦（那时新行已在页面上）。真实组件两处都保留（watch 里的 Iced 路径不受伤）。
  3. **页面长度夹取**（上面的 `item-count`）。
- **真实 CollectionView 在两条受检车道上被挡住的三道门，分开登记**（按 2026-11-28 裁定，各自有最小复现与归属）：
  | 门 | 最小复现 | 纯 master 对照 | 归属 |
  |---|---|---|---|
  | A · owned clone | 最小页面挂真实 CollectionView，**不带任何参数**：`collection_view.at` 的 `button (… disabled: .disabled …)`。替身里的同类形态是 handler 里 `var hi int = .count`（读取带默认值的 int 表头属性）。 | `--source` 装载：master 版停在 `:37:74`，改后停在 `:52:74`，同一条语句。受检 A2Vue 生成（`generate_package_front_sfc`）：v6/v7 两个变体同样停在这条。 | **PLAN-131**（已在修）。两条受检车道共用同一个 ace-core 校验。 |
  | B · `widget:context` 形状门 | `plan124_ace_vue_routes::ace_project_uses_the_checked_package_for_the_original_photo_gallery`（029 整工程）：`widget:context must bind one handler that stores the str token and int width in model fields`。 | 纯 master 上同一用例同一诊断（2026-11-27 对照）。 | **未定**。最小页面挂 CollectionView 时不触发（先停在 A），只在 029 整工程路径出现；归属需要 131 或另查，PLAN-131 台账里没有这一条。 |
  | C · 从包模块导入类型 | 最小页面只写一行 `use collection_view.collection_schema: CollectionItem`，不挂任何组件。 | 纯 master（auto-ui `882df947` + auto-lang `8a61741ae`）同样失败：`source.syntax: expected fn, found widget`。 | **未定**，与 A、B 都无关。029 的页面不导入包类型（AssetBrowser 收的是无类型 List），所以 029 不受它影响；但任何想用 `List<CollectionItem>` 的宿主页面都会撞上。 |
  - 附带线索（给 131，未独立验证）：int 表头属性在受检车道上**直接读会静默得到错值**（`.offset`、`.count` 让「已覆盖」判断为真），改成 `.to(int)` 才对；这比「拒绝」更危险。真实 CollectionView 里大量直接读 int 表头属性（`.itemCount >= 0`、`.itemOffset`），A 修好之后这里很可能还有一轮。
  - 复现留在 `plan-artifacts/plan-1135/t01/repro_type_import_gate.rs.txt`（门 C 的逐段二分）与 `control-master-s4-bisect.raw`（纯 master 输出）。
- **S4 之后仍然缺的**：真实 CollectionView 的窗口化行为在两条受检车道上都没有运行时证据（A/B 挡着）；上面那张表是替身的。131 交付后先跑 `plan1135_viewport_chrome`（换成真实组件）和受检 Iced 的对应用例。

**D-1135-4 ①（2026-11-28，auto-ui `4797a8ef`、`794fa293`）**

- **端点声明**：029 的 `src/back/api.at` 声明 `PhotoQuery`/`PhotoWindowRequest`/`PhotoItem`/`PhotoWindow`/`PhotoNeighborsRequest`/`PhotoNeighbors` 与 `photo_window`、`photo_neighbors`。函数体是没有原生照片臂的车道给的 `unavailable`。用例 `plan1135_the_gallery_api_yields_its_window_clients`：用 029 **真实的** `api.at` 生成客户端，两个端点都在，嵌套记录按形参名 `req` 投递，单层 `~PhotoWindow`。
- **数据源 store**：`src/front/gallery_store.at`（类型在 `gallery_types.at`）是不碰后端的纯状态机。页面喂它视口需要的区间（`Range`）和服务的应答（`Adopt`/`Failed`/`Item`），它告诉页面要不要发请求、发什么（`need`/`want_start`/`want_limit`/`want_snapshot`/`want_seq`）。规则：查询或翻页变化开新代次并丢掉版本；一代里首个应答定下快照；迟到的旧应答不发布；`stale_snapshot` 丢版本、下次不带版本重问；只有已载入窗口盖不住可见范围加 6 项余量时才请求，一次不超过 64 项；另给页长（`page_len`）和按 id 找到的条目字段（`Index`/`Item`）。
  - 用例 `plan1135_gallery_store`（受检包引擎装载真实 store 单元）6 例，三轮全过，单例 0.015–0.37 s：只请求视口需要的、一代一个版本、过期版本重问、失败不清空其他窗口、翻页映射与按 id 查找、store 源码里没有 scan 和 I/O。
  - 实现中确认的三条受检面事实：包面的记录类型写 `pub type X { … }`（`= { … }` 不被接受）；解析出的 JSON 数组要先落到无类型的列表变量（`var src = w.items ?? []`）才能取 `len`；列表赋值即移交，长度要在赋值前读。另：**`json.parse` 失败在受检车道上是派发错误，store 里的 `try/catch` 收不下**（与 PLAN-1134 D-1134-08 同族）。页面交给 store 的永远是类型化应答的序列化结果，所以不会触发。
- **页面双路径**（`app.at`）：`Env.track() == "ace"` 时 `win` 为真（受检编译器编译期折叠；旧 VM 得 `vm`、旧 Vue 得 `vue`）。窗口化逻辑全部在 `win` 分支里：AssetBrowser 的 `records`/`itemCount`/`itemOffset` 取自 store，`onrangeRequested` → `store.Range` → `photo_window(...).await` → `store.Adopt`；查询、排序、目录、翻页变化走 `store.Query`；选中、收藏、查看器对不在窗口里的照片按 id 取（`photo_neighbors` 定位 + 一项窗口）。收藏夹按 D-1135-1 留在前端（`win_view` 为假，走原 `GalApply`）。**旧车道的 scan 路径代码一行未改**，只是被 `if .win … else …` 包住；scan 在窗口化路径上仍被调一次，但只留子目录树和「根目录缺席」状态，不留整目录条目。
- **验证到哪一步**：
  | 命题 | 证据 | 结论 |
  |---|---|---|
  | 端点声明能生成受检客户端 | 上面的 API 用例 | 已验 |
  | 数据源逻辑正确 | store 6 例 | 已验 |
  | 新端点声明不破坏旧车道的 Rust 后端生成 | 旧 VM 产品门里 029 的生成后端编过并就绪 | 已验 |
  | 页面接线不破坏旧车道的前端编译 | 接线前后旧 VM 门停在同一条既有错误（链接阶段，在编译之后） | 已验到编译 |
  | 旧车道运行时仍走 scan | — | **未验**：029 的旧 VM 腿在 master 上到不了界面（见基线） |
  | 受检两端运行时走窗口查询 | — | **未验**：029 在两条受检车道上都装不进去（门 A/B；`--project` 装载另停在 `expected fn, found widget`，同样在 master 上如此） |
  - 接线里还有两处**没有任何车道执行过**、需要在能跑的时候重点看的写法：`while` 循环里的 `.await`（`GalWindow` 的过期重试）；`json.stringify` 序列化类型化应答再交给 store。
- **已知限制**：进目录时仍有一次完整 scan（为了子目录树），10,000 项目录下是一整份响应。首期把它记为下一步：给服务加一个只列子目录的轻端点，或在 `PhotoWindow` 里带上子目录。

**D-1135-4 ②（2026-11-28，auto-ui `ccf3579a`、auto-lang `3be0cf718`）· 运行时验证**

用户要求把运行时验证补上。①的表里「受检两端运行时走窗口查询：未验」至此改为**已验（页面逻辑层）**；①里「`Env.track() == "ace"` 由受检编译器编译期折叠」「`while` 里的 `.await`」两处说法已被本段取代。

- **先说方法**：`source.syntax: expected fn, found widget` 不是原因。AGE 面解析一旦失败会依次回落到其它面，最后报出来的是回落面的诊断，真因被掩盖。所以此前登记的「029 `--project` 装载停在 `expected fn, found widget`」和门 C 的报错文本都不能当证据用；要定位只能用一个探针工程，从能装载的最小页面起逐块加真片段，看第一处**没被掩盖**的诊断。探针留在 `plan-artifacts/plan-1135/t01/probes/`。
- **逐层剥出的五条真因**（都有探针复现）：

  | 真因 | 被掩盖后看到的报错 | 处置 |
  |---|---|---|
  | auto-ui 的包面 prep 把 store 的记录导入内联进页面并清掉页面自己的导入行；绑定器「把 store 引用的导入继承给消费者」时不知道，又加了一条同名导入 | `duplicate declaration GalleryItem` | auto-lang 绑定器：消费者已声明同名项就跳过继承（`3be0cf718`） |
  | `normalize_legacy_json_import` 在页面单独解析失败时静默返回；绑定了 store 的页面单独解析必然失败 | `unknown module auto` | auto-ui prep：这种情况下按行清掉裸的 `use auto.json` |
  | store 消息在 `try` 块内、`while` 循环体内都绑不上 | `model has no field store` | 页面：store 调用移到块外；过期版本的重试改成第二个处理块（消息自递归被 `handler-cycle` 拒） |
  | `Env.track()` 只在 **store** 的处理块里被接受（013 即如此写），widget 处理块里不行 | `model has no field store` | store 的 `Init` 读车道（`windowed`），页面读 store |
  | **记录类型的端点形参**：生成的绑定把请求打包成动态值，被 widget 运行时 MIR 校验拒绝；标量形参加含记录列表的应答可以通过 | `verify widget runtime MIR … mir.dyn.whitelist` | 两个窗口端点改成标量形参（`PhotoQuery`/`PhotoWindowRequest`/`PhotoNeighborsRequest` 三个类型随之删除）；原生臂同时接受嵌套与扁平两种请求体 |

- **运行时用例抓出的接线缺陷（两处，已修）**：
  - 目录变化后（`ReloadDir` → `GalApply`）窗口化路径只是把 store 里的**旧内容**重新发布一遍，不会重新查询，网格停在旧数据直到改查询或翻页。现在 store 有 `Refresh`（同一查询开新代次、丢版本与窗口），页面 `GalWinRefresh` 用它重新读取当前可见区间。
  - 邻居应答用 `null` 表示「没有前驱/后继」和「未知照片」，而声明的记录没有可选字段。对含 `null` 的记录做 `json.stringify` 触发 `DynTypeMismatch`，`try/catch` 收不下。原生臂现在按声明的形状应答 `""` 和 `0`，与生成后端自己的应答体一致。
- **①里列为「没有任何车道执行过」的两处写法**：`while` 里的 `.await` 已不存在（重试不再是循环）；`json.stringify` 序列化类型化应答再交给 store **已验可行**；按声明类型直接读应答字段（`around.position` int、`around.prev` str）**已验可行**。
- **用例** `plan1135_gallery_runtime`（auto-ui）：把 029 真页面的消息声明、模型和全部窗口化处理块原样拼在一组按钮后面，在进程内会话与回环代理两种拓扑各跑一遍，70 张照片（mtime 有并列、含中文文件名）。逐项断言：首个窗口是页顶加余量（7 项、偏移 0）、总数 70、页长 50、版本号形如 `v…`；首尾项次序与并列规则；往下游翻页得到 24 项 @ 偏移 34 且与首窗口同一个版本号；窗口外的照片按 id 取到并进入查看器；序列两端（无前驱/无后继）前驱后继为空串；目录新增文件后刷新得到总数 71、新版本号、新次序。
- **仍然未验**（与此前相同，原因未变）：真实 CollectionView 的窗口化运行时行为（门 A/B，等 PLAN-131）；029 **整页**在受检车道（视图里挂着 AssetBrowser / ImageViewer 包控件）；旧 VM 车道的运行时（029 旧 VM 基线在 master 上是红的）；T-04 的 1,000/10,000 项规模。
- **给受检车道债务表的限制清单**（每条都有最小复现，归属待定，本计划未动）：store 消息在 `try`/循环体内不绑定；`Env.track()` 不进 widget 处理块；记录类型的端点形参过不了 MIR 校验；AGE 面解析失败时报回落面的诊断（掩盖真因）；含 `null` 字段的记录 `json.stringify` 触发不可捕获的陷阱；包面 prep 与绑定器对 store 导入继承的不一致（已修）。

**D-1135-4 ③（2026-11-28，auto-ui `b17f47be`、`e2261e5a`、`07dfd38f`）· 整页重新定因、规模档、旧 VM**

用户要求继续处理「仍未验」四项。不需要等 PLAN-131 的三项都做了；真实 CollectionView 那一项仍被 131 挡着。

- **029 整页在受检车道重新定因**（②的「视图里挂着包控件」只是猜测，不是原因）。做法：在工作树同深度放一份 029 副本，对 `on` 的每个处理块轮流把块体换成空操作，自动跑探针；脚本 `bisect_arms.py` / `bisect_stmt.py`。剥出的真因依次是：
  1. **无类型标注的列表模型字段**（`var fav_records = []`，master 既有 7 个）在处理块里读不到，报 `no local named self`。这是整页的首要真因；补上 `List` 即过。
  2. `GalSel` 与 `ToggleFavSelected` 在 `try` 块里发 store 消息（我接进去的），按 ② 的同一种改法移到块外。
  3. 处理块里的**注释**拼出 `Env.track()` 这几个字就会触发车道检查（扫描不排除注释），是我这次加的注释，已改写。
  4. 记录字面量里的**中文字符串**（`{label: "全部"}`，master 既有 3 处）让整个 widget 块解析失败。未改（产品文案）。
  5. 以上都过了之后，装载停在 AV **所有权分析的冻结预算**：`…runtime_handler_0_4 needs ~30315984 b`。未改（冻结预算，不在授权面内）。
  - 结论：029 整页在受检车道仍然装不进去，但门从「两条报错文本」变成了上面 5 条可复现的事实；第 4、5 条登记为 D-1135-12、D-1135-11，第 1 条为 D-1135-10。**即使 131 交付，整页还要过第 4、5 条。** 视图另有一条未被掩盖的 `$event requires an event binding on a declared child widget`（`child-event-site`），排在上述之后，尚未定因。
- **规模档（页面逻辑层）**：`plan1135_gallery_runtime` 新增一个默认忽略的规模用例（`P1135_SCALE=<张数>`，两拓扑各跑一遍同样的全流程）。1,000 项：4.7 s / 5.1 s；10,000 项：6.8 s / 7.6 s（含约 3.5 s 装载），全部断言通过。
  - 首跑 10,000 项红过一次，是用例的期望模型错了：并列项的次序键是服务的**自然序**（`img_295` 在 `img_1146` 之前），70 / 1,000 项时与普通字符串序碰巧一致。已按服务的规则改写期望。
  - 这只是页面逻辑层的规模；真实 CollectionView 的窗口化规模仍属 T-04。
- **旧 VM 车道**：029 的 `json_is_valid`（旧 VM 没有这个符号）换成就地判断（首尾非空白字符是方括号 + 解析一次），`use std.json` 一行删除。旧 VM 产品门（`verify_asset_picker.py --backend native`，依赖来源一致：主检出的 `auto.exe` 与语言 / web 根 + 工作树工具）：
  | 版本 | 结果 |
  |---|---|
  | 本计划版本（`07dfd38f` 的工作树工具） | 27 过 / 1 败 / 3 未跑，604 s |
  | 对照：master 的 029 页面 + 仅这一处替换 | 28 过 / 1 败 / 3 未跑，486 s |
  - 「V-04 029 库面消费 AssetBrowser（真实 scan）」两版都通过——**旧车道运行时仍走 scan，已验**，②表里那一行至此关闭。
  - 失败的一例两版相同：「V-04 029 选择身份 → 查看器」（选中后进不了查看区），其后的 3 条腿因它未跑。**master 既有**，与本计划无关，登记为 D-1135-13。两版通过数相差 1 是重试轮次不同，不是回归。

**D-1135-3 落定（2026-11-28，auto-lang `c75c44458`、auto-ui `daadad37`、`fd47d761`、`6e153a22`）· 真实 CollectionView 在两条受检车道上运行**

用户告知 PLAN-131 已完成。先对齐基线（两仓 master 各 23 个提交合入本计划分支，无冲突，本计划既有用例全绿），再用事实核对。

- **131 没有解除这道门。** 它的归档台账（Q1，用户 2026-11-27 裁定）把 11 例不能复现的首错分成三类，「各类开一个 AutoLang 实现刀；本计划只做最小复现与移交，不自行修」。相册相关的是 A 类（组件切片不收列表字段 / `owned clone`，含 029）和 B 类（`collection_view` 的 `owned clone`，含 027），两刀在台账里都是「未立项、待移交」。对齐后挂真实 CollectionView 的最小页面仍报 `verify.type-mismatch: collection_view::collection_view:54:74: owned clone requires the same owned source and result type`。
- **本计划自己解开了**，共三处（都在本计划改过的文件里，不触 resolve.rs / verify.rs）：
  1. **`widget:context` 规则只认小写 `str`**。带旧 VM 守卫的组件（CollectionView 就是）进到这条规则时，文本字段被拼成 `Str`；语言其余地方都把 `str` / `Str` 当同一个类型，这条规则的严格相等是例外。放宽后 `Str` 也算（auto-lang `c75c44458`，附两个单元用例）。
  2. **把布尔模型字段直接传给按钮的 `disabled` 参数会被校验器以 `owned clone` 拒绝**，写成 `.disabled == true` 就过。CollectionView 视图模式按钮的两处改成后者（auto-ui `fd47d761`）。这是绕开校验器，不是修复，登记为 D-1135-14。
  3. **A2Vue 宿主只在滚动容器的 `style` 属性里找 `overflow-auto`**，真实组件把这些类写在 `class` 上，所以首屏从不投递区间（替身用的是 `style`，S4 时没暴露）。两个属性都读（auto-ui `6e153a22`）。
- **T-04 的结果**（真实组件，两车道各一组用例，挂同一份最小宿主页）：

  | 判据 | Iced（无头，`plan1135_collection_seam`） | A2Vue（真实 Chromium，`plan1135_collection_chrome`） |
  |---|---|---|
  | 首屏按可见范围请求 | `[0,21)` ×3 → 请求 `(0,27)` | 3 列，请求 `[0,27)` |
  | 占位卡 + 真卡片 == 总数 | 无头不渲染，不适用 | 27 + 73 = 100 |
  | 已覆盖的范围不再请求 | 窄屏 `[0,7)` → 不变 | 一列 → 不变 |
  | **换列时声明列数 / 实际网格 / 请求区间一致** | 一列投递与三列投递各得对应区间 | 一列滚动到未载入的行 → 请求恰为 `[11,30)`（可见行 × 实际列数 ± 6）；放回三列 → `[0,27)`，与首屏相同 |
  | 键盘越窗 | End → `(93,100)`；Home → `(0,7)`；方向键落在窗口内不请求 | **未过**：按键到达组件的处理块，组件未处理（方向键同样不动焦点），登记为 D-1135-15；用例里记为已报告项，不作门槛 |
  | 键盘请求不被同一投递挤掉；视口移动后恢复跟随 | 已验 | 随上一项 |

  - A2Vue 的键盘问题不是窗口化逻辑引入的：组件入口条件逐项核对过（条目数 100、状态 ready、未禁用、配置无错、条目标识比对通过），卡点在 `.Move` 之后的某处，未定位到。方向键也不动，所以是该组件第一次在 A2Vue 车道上运行时暴露的既有问题。
  - 两条车道上的首次红都是用例的期望写错（已覆盖不重请求、键盘请求不被挤掉、宿主页在循环里复用列表变量被 Iced 校验拒绝），不是组件行为。
- **S4 的替身用例保留**（`plan1135_viewport_chrome`），它的键盘判据仍只在替身上成立。
- **仍然未验**：029 整页在受检车道（D-1135-11、D-1135-12）；A2Vue 上的键盘导航（D-1135-15）；真实窗口里的鼠标滚动与焦点呈现（两车道用的都是无头 / 无头浏览器）。

**旧 VM 车道 029 基线（T-01 余项，2026-11-28）**

- `links` 冲突的来源：生成的后端把语言仓解析到工作组、把 web 仓解析到主检出，同一个 `auto-web-contract` 以两个路径出现。`AUTO_WEB_SOURCE_ROOT` 在这条路径上不生效。
- 三次一致的运行（依赖来源一致）：主检出工具 + 主检出；工作树工具 + `AUTO_LANG_ROOT`/`AUTO_WEB_SOURCE_ROOT` 指主检出（两次）。结果相同：**AssetPicker 26 例全过；029 的腿 `not_run`**。
- 029 腿的原因与工具新旧无关：后端正常就绪，前端 VM 会话链接失败 `Undefined symbol: json.json_is_valid in module App`。这是 029 现有的 `use std.json: json_is_valid`，在 master 上即如此，与 PLAN-1135 无关（029 的这行没动）。新构建的工具（master + 本计划提交）与 11-19/11-26 的旧二进制结果相同。
- 结论：**029 的旧 VM 车道基线在 master 上是红的**，按环境/上游阻塞记录，归 AutoLang 旧 VM 的 std.json 导入面；它同时挡住了「旧车道运行时仍走 scan」的验证。证据 `plan-artifacts/plan-1135/t01/gate-asset-picker-{main,wt,wt2}/`。
- **用户裁定（2026-11-28）**：
  - 格子几何**确认采用作者声明几何，限固定行高**。追加一项验证：窗口缩放导致换列时，声明列数、实际网格与请求区间三者一致。
  - **先做 S4**：在受检 A2Vue 的真实浏览器里验证占位卡、`rangeRequested`、键盘越窗，可以先用最小页面挂真实 CollectionView。若被 `widget:context` 门拦住，把它与 Iced 的 owned clone **分开登记**，拿最小复现确认归属。
  - **D-1135-4 照原裁定**：先补 029 的端点声明和能独立测试的数据源逻辑，验证受检两端走窗口查询、旧车道仍走原 scan。旧 VM 基线用**依赖来源一致的干净工作组**补跑；当前 `links` 冲突按环境阻塞记录。
  - **D-1135-3 照原裁定**：131 交付 owned clone 修复后，先用原版 029 验证受检 Iced 装载，再用 1135 版本跑真实窗口交互与 1,000/10,000 项规模验收。
  - 记账口径：S3 记为「宿主区间投递已验」；T-03 与 T-04 等各自的产品证据齐后再关闭。131 解除的是 Iced 装载阻塞，1135 自己的窗口化行为仍要在两端验收。

## 5. 详细设计

### 查询与范围（T-02）

029 的 `src/back/api.at` 新增两个端点，由原生照片臂在同一授权根上直答，merged 与 split 同一条 `route_request` 路径：

| 端点 | 形状 | 约束 |
|---|---|---|
| `photo_window(req PhotoWindowRequest) PhotoWindow` | 请求 `{query: PhotoQuery, start: int, limit: int, snapshot: str}`；查询 `{dir: str, search: str, sort: str}`（`"mtime_desc"`/`"mtime_asc"`）；结果 `{status, start, items: []PhotoItem, total: int, hasMore: bool, snapshot: str}` | `0 ≤ start ≤ 10_000_000`、`1 ≤ limit ≤ 64`、`search ≤ 256` 字符、`snapshot ≤ 256` 字符。条目带稳定 `id` 及网格卡片所需元数据 |
| `photo_neighbors(dir str, id str, search str, sort str) PhotoNeighbors` | 结果 `{status, prev: str, next: str, position: int, total: int}` | `position` 是该 ID 在同一有序结果中的绝对行号；`prev`/`next` 为空串表示端点 |

- **先筛选后排序再取范围**。排序键为 mtime，稳定资源 ID 作 tie-break，同一查询与快照内确定。`total` 是筛选后的准确总数。空结果和越过末尾的合法起点返回空窗口。UI 把 1 基页码映射为 0 基区间 `(page-1)·pageSize`。
- **具名终态走业务值**。非法范围、未授权目录、过期快照、索引不可用分别以 `status` 的 `invalid_range`、`unauthorized`、`stale_snapshot`、`unavailable` 返回，HTTP 200。原因是 D-1134-08：包车道里非 200 的服务拒绝收不进 `try/catch`。这些状态不触发全量回包，响应里 `items` 为空。
- **服务 owner**。授权根与目录定位沿 `photo_service` 现有路径校验。目录首次建索引允许一次冷枚举。有序索引按（授权根、目录）缓存在 `NativePhotoState`，同一快照的后续取页只做索引定位与范围拷贝。缓存上限候选为每应用 8 个目录、按 LRU 淘汰，T-02 实测后冻结。scan 的原入口不动，继续由旧消费者使用。
- **快照**。快照是不透明串，绑定（进程随机数、授权根、目录、筛选、排序、数据集版本）。同进程内另一会话或另一查询拿来用即 `stale_snapshot`。数据集版本的判定机制是假设：以目录元数据（mtime、项数）做廉价指纹，每次窗口请求只做一次 `metadata`，不重枚举；目录列表变化后旧快照作废。T-02 用「两次请求之间增删一个文件」验证，机制不成立时回到本节修订。

### 版本接纳规则（T-03，F1135-03）

- **代次**。查询的目录、筛选或排序变化即开新代次，代次由应用数据源持有（实例、查询 id、序号）。
- **建版的唯一提交点**。一代里不带快照发出的首个请求由服务端按查询键钉住版本；同代的后续请求携带已接纳的快照。客户端的接纳点是**该代第一个到达的响应**：它的快照成为已接纳版本，此后同代响应的快照与之不同即丢弃且零发布。
- **重新建版后迟到窗口的命运**。出现上述不同、或任一响应报 `stale_snapshot`，数据源把当前代整体作废（在途请求标记失效、迟到回包零发布、窗口缓存清空），并开新代次从首项目标窗口重取，再发布它的总数与条目。已作废代次的响应一律不发布，禁止混版。
- **在途上限的口径**。每实例**有效**在途请求 ≤2；被取代的请求在取代时刻即不计入，传输侧尽力取消。两端 UI 的总数、占位和缓存只能对账到同一个已接纳版本。
- **失败隔离**。读取失败只标记对应窗口为可重试，不清空其他窗口与已接纳版本；重试走同一代次同一范围。查询失败是否对应用可观察取决于 G-1135-03（§8 停止条件 2）。

### 组件接缝（T-03，F1135-01）

新增可选 prop，缺省时行为逐字节不变（AssetPicker 等既有消费者不受影响）：

| 组件 | 新增 | 语义 |
|---|---|---|
| CollectionView | `itemCount: int = -1`、`itemOffset: int = 0` | `itemCount ≥ 0` 时为页逻辑长度，`itemOffset` 是 `items[0]` 的页内绝对位置。布局高度、Home/End/方向键按逻辑位置计算；位置落在已载入窗口内才取条目，窗外位置上行 `rangeRequested` |
| CollectionView | 事件 `"rangeRequested"(str)` | `{instanceToken, scopeId, baseRevision, start, end, focusIndex}`，`[start, end)` 为页内半开区间，含缓冲。视口或列数变化、键盘移入未载入位置、逻辑长度变化时发出 |
| CollectionView | 占位 | 已载入条目照常渲染，渲染带内的未载入位置画不可操作的占位卡 |
| AssetBrowser | `pageLength: int = -1`、`pageOffset: int = 0`、事件 `"rangeRequested"(str)` | 透传给 CollectionView；`loading` 不再整体禁用格子，只对未载入位置画占位 |

- **视口来源**。Iced 侧由宿主把滚动容器的可见行区间与列数换算成条目区间，经新的绑定事件 `"widget:viewport"` 交给组件；Vue 侧由生成组件在滚动容器的 scroll/resize 上计算。两者是本计划新增的接缝，机制待 T-01 证实（G-1135-05、G-1135-06）。网格需固定行高，行高与列数的取法以 T-01 实测为准。
- **窗口缓存**。应用数据源每实例持有目录照片元数据缓存，上限 192 项，LRU 淘汰；当前选中与预览中的条目钉住不淘汰，钉住项计入上限。
- **窗外资源的读取归属**。选中或预览中的资源被逐出后，应用按 ID 取回：先查缓存，未命中则以 `position` 发一窗 `limit = 1` 的请求。旧绑定（旧 scope、旧 revision、旧实例 token）仍由 AssetBrowser 既有校验拒绝。
- **查看器导航**。上一张/下一张改用 `photo_neighbors`，在当前筛选排序域内循环，语义与现状一致。
- **收藏**。`ToggleFav` 的元数据改从缓存或按 ID 取回，不再读全量 `.photos`；持久化键与记录形状不变。

### 冻结的视口输入（F1135-02）

规模验收用固定视口、固定布局：网格 2 列 × 3 行可见，上下各 1 行缓冲，单次需求 12 项，远小于页大小 50。按事件断言后端收到的范围与累计条目，覆盖首屏、窗内滚动、跨入未加载窗口。整页预取（首屏请求 `limit = 50`）是**应当失败的对照**。需要两段的请求与逐出用组件级定向用例覆盖：逻辑页 1,000 项、单次需求 100 项（两次 ≤64 的请求），以及累计滚过 300 项后缓存 ≤192 且旧窗口被重新请求。

### 规范增量

| delta_id | 方式 | 目标 | 规则变化与理由 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-media-core/project.md` | 记录已验授权目录的有序窗口、索引热读、具名终态走业务值及媒体 ID 合同 | AC-01、AC-03、AC-04 |
| SD-02 | modify | `auto-ui/docs/specs/ui/asset-browser.md` | 区分业务查询、公开页码和可见窗口；记录页逻辑长度、占位、`rangeRequested`、窗外已选资源的读取归属与稳定选择 | AC-02、AC-03 |
| SD-03 | modify | `auto-ui/docs/specs/runtime/virtualized-list-rendering.md` | 在已交付的固定行高与 VM 行为之上，具名新增受检 AV 与 Vue 的视口到数据源接缝（`"widget:viewport"`、`rangeRequested`）与远端窗口的计数口径；原文的「远程按需取数」排除项改为指向本节 | AC-02、AC-04 |

## 6. 测试设计

本次交付的测试范围见 §0 r3。下表保留原 029 全量用例及判据，具名移交的产品腿待后继实测。

以下均待实施。T-01 在 `plan-artifacts/plan-1135/fixtures/` 冻结 1,000/10,000 项的种子目录与独立预期 ID 序列，包含 Unicode、保留字符、同排序键（同 mtime）以及跨窗口的筛选命中。预期序列由独立脚本按目录清单自行排序产生，不复用被测实现。日常用例消费已准备好的夹具，不在测试里生成；每例 ≤10 秒，产品实窗与规模计量按实际步骤单独计时并分列冷启动、索引准备、热查询、执行与清理。

| 用例 | 任务与验收 | 实际入口与输入 | 可判别结果 |
|---|---|---|---|
| V-01 | T-02 / AC-01 | 新 `crates/auto-ui-runtime/tests/plan1135_photo_window.rs`：生成客户端经 merged（`route_request` 进程内）与真实回环 HTTP 请求同一授权相册查询服务。覆盖搜索、正反排序、同键跨页、空结果、非法范围、未授权目录、过期快照。 | 与独立预期序列逐 ID 对证；筛选和排序发生在截取范围前；同键顺序确定。四种拒绝分别可观察（`status`），未授权无数据，单响应 ≤64 项。 |
| V-02 | T-03 / AC-02 | 正式受检 AV/Iced（`ace_node_desktop_window --project` 加脚本夹具）与受检 A2Vue/Chrome（`examples/ui/ace-web-lane/tests/test_p1135_029_window_chrome.mjs`，`AUTO_UI_ACE_WEB_E2E=1`）打开原 029。记录视口变化、`rangeRequested`、真实请求、渲染项与选择。覆盖首屏、滚动、直接跳页、列数变化、目录与搜索切换。 | 首屏请求范围 ⊂ `[0, 12)`；窗内滚动只请求缺失区间；累计条目在滚到之前 <50。跳页命中的是独立预期的范围。键盘、指针与预览指向同一资源 ID。空态可观察。 |
| V-03 | T-03 / AC-03 | 真宿主发出 A 查询后延迟其回包（`AUTO_UI_CHECKED_LATCH_HOLD_MS` 同族夹具），B 先送达，随后交付 A。交错覆盖筛选、目录、快照变化、页面卸载，另注入一次读取失败。复用 PLAN-117 的资源预览与失败恢复输入。 | 旧结果零发布；快照失效后只重建相应查询范围；修复后可重试。查询失败不清空无关窗口。原预览、收藏跨目录、授权和资源失败恢复通过。 |
| V-04 | T-04 / AC-04 | 真实 029，§5 冻结视口，1,000/10,000 项。分别追踪冷建索引、已预热同一快照首窗口、滚动和跨远端跳页。对照为改动前的整目录路径（旧 VM 车道基线）。 | 两规模的窗口取行与构建计数相同，构建仅限可见及缓冲项。热跳页不重枚举目录（`list_directory` 调用数为 0）或物化全匹配结果。量化冷扫描、热读行数、响应字节、驻留项数与输入到首帧延迟。 |
| V-05 | T-02/03 / AC-01、AC-03 | `plan1135_photo_window.rs` 与数据源定向用例：同代次两个范围交错；失效后旧页迟到；跨查询、跨授权会话重用快照；重新建版后在途窗口迟到。 | 同代两范围返回同一快照。跨查询/跨会话快照一律 `stale_snapshot`。重新建版后旧代窗口零发布；总数、占位、缓存全部等于新已接纳版本。 |
| V-06 | T-03 / AC-02、AC-04 | 组件级定向用例（`plan1135_collection_window.rs`）：逻辑长度大于已载入窗口；Home/End/方向键移入窗外；窗外已选资源逐出后的选择与预览；两段请求；300 项累计后的逐出。 | Home/End 落在逻辑首尾而非已载入首尾；窗外位置触发 `rangeRequested` 而非越界或静默不动。逐出后已选资源仍可预览，旧绑定被拒。两段请求各 ≤64 且覆盖全集。缓存 ≤192。缺省 prop 下既有用例逐项不变。 |

**门禁**。AutoUI 定向：`cargo nextest run -p auto-ui-runtime --features ace-bridge --test <plan1135_*>`，及受影响的 `asset_browser_component`、`plan126_vlist`、`plan117_*`、`plan124_*`、`plan1134_*`。AutoLang 按实际改面用 `cargo t auto-media-core api`，如无改面则不跑。Windows 具名排除 Linux/WSL 用例。

**角色**。实施、内检与终审由同一目标会话链承担，复审为独立上下文、同一工作树；未指派不同的终审人。

## 7. 验收标准

AC-02～04 中的 029 受检整页与 A2Vue 键盘导航按 §0 r3 具名移交。本批窗口查询范围仍须逐条验证，终审表分别记录实测结果及移交状态。

| ID | owner_stage | 标准 | 验证 |
|---|---|---|---|
| AC-01 | work | 两种适配器在同一授权与快照规则下返回正确的有序区间，支持准确总数和远端跳页。非法范围、未授权、失效结果以具名业务终态可观察，未授权无数据。 | V-01、V-05 |
| AC-02 | work | 原 029 在 AV/Iced merged 和受检 A2Vue split 中通过视口取窗口：首屏请求远小于页大小，滚动、跳页、筛选、变列守住原交互；键盘越窗、旧窗口逐出后已选与预览资源仍可操作，旧绑定被拒。计数取自实际消费路径。 | V-02、V-06 |
| AC-03 | work | 慢回包、卸载、失效与错误后重试保持状态一致：旧结果零发布、总数与缓存只属于一个已接纳版本、查询失败不清空无关窗口。原 029 预览、收藏与媒体权限及失败恢复通过。 | V-03、V-05 |
| AC-04 | work | 单回包 ≤64 项，有效在途 ≤2、每实例目录照片缓存 ≤192 项。固定视口（需求 12 项）下两个规模的热查询取行、传输条目与构建量相同，远端页读取无重扫。冷扫描、热请求字节、驻留和帧耗时有分段实测。整页预取对照能被 V-02 的断言判负。 | V-02、V-04、V-06 |
| AC-05 | review | 逐条独立复核 AC-01～04，验证原项目接线、独立排序预期、后端扫描和前端构建计数，以及规范候选。 | 冻结评审提交与复现证据 |
| AC-06 | merge | 沉淀已验规范、核对交付身份。归档时更新设计指向本计划的链接，完成属主材料和工作树清理。 | 交付与清理收据 |

## 8. 执行步骤

实施前有原生 TODO 工具时登记下列任务 ID，按依赖执行。

- [ ] T-01 冻结 029 基线与视口接点
  - work，依赖 PLAN-1134 交付（已满足）。只读取证加隔离材料目录内的探针，不改实现。产出决策物写回 §4/§9：
    - G-1135-01 包车道同一实例能否同时两个 HTTP 在途；`.await` 客户端在 029 上的实际调用形状。
    - G-1135-02 029 在 merged 与 split 下原生照片臂是否先于会话派发命中；旧 VM 车道（`auto run -r vm`）启动与 scan 是否仍通。
    - G-1135-03 读取失败（传输失败、超时）在包车道能否被应用数据源观察为可恢复终态。
    - G-1135-04 029 当前 master 的受检 AV/Iced 与受检 A2Vue/Chrome 基线是否仍通（PLAN-117 结论在 1134 合入后的现状）。
    - G-1135-05 受检 Iced 车道的网格行高与列数如何取得；VList 几何台账能否复用；`"widget:viewport"` 的派发点。
    - G-1135-06 Vue 生成组件能否拿到滚动容器及其尺寸。
    - 冻结两规模夹具、独立预期序列、索引预算、目录导航与收藏兼容对照；核对 AutoLang 是否有代码改面。
  - **停止条件**（任一成立即 `blocked`，提交原入口、最小复现与可行选项）：
    1. 需要 D-1134-08（服务拒绝不可捕获）或 D-1134-02（A2Vue `double free`）的修复才能推进。
    2. G-1135-03 显示读取失败对应用不可观察，而业务值终态无法覆盖传输层失败。
    3. 受检 Iced 或 Vue 车道取不到可见区间，窗口化需要改动 PLAN-126 已交付的固定行高合同。
    4. 旧 VM 车道的 029 无法启动。
    5. 需要改 AutoWeb 或本仓集之外的仓。
- [ ] T-02 实现类型化相册窗口查询
  - work，依赖 T-01。`src/back/api.at` 两个端点、原生照片臂的窗口与邻居路由、有序索引缓存、快照与具名终态。执行 V-01、V-05 的服务侧。
  - **2026-11-27 进度**：查询服务、两个适配器的接线、生成客户端的绑定与 V-01/V-05 的服务侧断言已提交并测过（见 §9）。未做：029 `src/back/api.at` 的端点声明与启动器/夹具里的 split 登记——前者等 D-1135-4，后者已做：auto-ui `c9a21f07` 给启动器 `prepare_checked_back_topology` 的两个分支与窗口夹具登记了照片根（根取 `AUTO_PHOTO_ROOT`）。启动器新例 `plan1134_launcher_tests::photo_window_reads_are_registered_in_both_topologies`：split 经真实回环、merged 经进程内会话各取回一个窗口，4/4 过，新例 0.037 s；`plan1135_photo_window` 复跑 2/2。夹具 merged 分支冒烟启动正常（随后停在已知的 029 基线红）；夹具 split 分支对 `src/front/app.at` 形态的入口本来就起不来（`split topology needs a project directory above the entry`，先于本计划存在，未改）。**构建须带 `--locked`**：不带时夹具构建在 `layout.rs`/`host.rs` 报 `native_dock::Size` 不是 `Copy`，带 `--locked` 通过，差异来自依赖解析，未深究。
- [ ] T-03 连接 029 可见窗口与数据源
  - work，依赖 T-02。CollectionView/AssetBrowser 接缝、视口来源、应用数据源（代次、版本接纳、缓存、在途上限）、029 的选择/预览/查看器/收藏改接。执行 V-02、V-03、V-06 与 V-05 的客户端侧。
- [ ] T-04 验证原项目与规模约束
  - work，依赖 T-03。真实产品双端执行 V-04 与媒体回归，锁定实际入口和可复验样本。
- [ ] T-05 独立复核查询与产品实测
  - review，依赖 T-04。核 AC-05 与 SD-01～03。
- [ ] T-06 合入并沉淀按需读取契约
  - merge，依赖 T-05。执行冻结改面并集并按 AC-06 收尾。

## 9. 复审记录

- 2026-11-24，`stage: new` · `PLAN-1135:r1` · `outcome: blocked`（待用户审阅，实施依赖 PLAN-1134 正式交付）。本稿新增 T-01～T-06、AC-01～AC-06。依赖满足且获确认后进入 work/T-01。

### 2026-11-25 草案复审

`stage: review | review_scope: draft contract | plan_id: PLAN-1135 | plan_revision: 1 | outcome: needs_replan | next: new/r2 after aligning PLAN-1134 output`

起草会话复审，按当前主线源码重建证据。草案提交 `aef994f2a4acf64e40ac231ea4d5de9152259787`。本次读 AutoLang `3cca8d352a875fff8d8529bb15be95844fe8e64e`、AutoUI `13ebba61e98b01e573213603c6b5412712ad47ed`、AutoWeb `0cfc7c78446650631d244a9ea442d28635072958`。规范依据为媒体核心、AssetBrowser 和已交付的 VList。尚无本计划实施工作树或运行验收。草案状态维持 `drafting`。

| Finding | 涉及 | 证据与草案关闭条件 |
|---|---|---|
| F1135-01 · P1 | T-01/03，AC-02/03，SD-02/03 | AssetBrowser 把 `records` 当当前页并在加载时禁用格子。CollectionView 用已传入 items 的长度布局、按这些 items 计算 Home/End。029 的选择和收藏又查全量 `.photos`。r2 给出页逻辑长度、绝对位置、占位与窗口缓存的组件接缝，明确窗外已选资源和预览的读取归属。T-01 验证响应式网格的行高与换列如何定位。V-02/03 验证首屏缺项、键盘越窗、旧窗口逐出后仍可操作合法的已选/预览资源，同时拒绝旧绑定。 |
| F1135-02 · P1 | T-01/03/04，AC-02/04 | 默认 50 项一页，小于单回包上限 64。若首屏整页取 50 项，两个规模仍可能得到相同的读行和构建统计，并且后续无缺页请求。r2 冻结可见加缓冲项数显著小于 50 的真实输入，按事件断言后端请求范围与累计条目，覆盖首屏、窗内滚动、跨入未加载窗口。以整页预取作为应失败的对照，另覆盖需要两段的请求与逐出。 |
| F1135-03 · P1 | T-01/02/03，AC-01/03 | 草案允许两请求同时在途，V-03 没有明确同一代次首窗建快照、后续页绑版本及失效时另一路仍在途的判据。r2 定义首窗建版的唯一提交点和重新建版后迟到窗口的命运。V-01/03 补同代次的两个范围交错、失效后旧页迟到、跨查询和跨授权会话重用快照拒绝。两端 UI 的总数、占位和缓存始终可对账到同一个被接纳版本。 |
| F1135-04 · P2 | T-01，SD-03 | PLAN-126 已归档。`8e31cd0e` 是当前 AutoUI HEAD 的祖先，草案引用的工作树 `fbabf41d` 不是祖先。r2 改用交付基线并修正 Design 61 和本计划的两条失效链接。SD-03 以 `modify` 扩展已存在规范，保留其已交的固定行高和 VM 行为，具名新增受检 AV 与 Vue 的按需覆盖。 |

内容与链接核查覆盖 Design 61 及两份计划，共 23 条链接，0.007 s，两个失效路径见 F1135-04。产品测试 0、新用例 0，AC-01～06 尚未执行。PLAN-1134 仍是实施前置，r2 需复核其交接物包含结构化请求和返回值。

### 2026-11-27 r2 修订

`stage: new | plan_id: PLAN-1135 | plan_revision: 2 | outcome: pass | next: work（T-01）`

- **F1135-04 关闭于合同**。PLAN-1134 已合入归档，交接物含结构化请求体与单层 `~T` 客户端（§4 基面）。PLAN-126 引用改为交付提交 `8e31cd0e`，Design 61 的归档链接同步修正。SD-03 改 `modify`。
- **F1135-01 → §5「组件接缝」**：`itemCount`/`itemOffset`、`rangeRequested`、占位、窗口缓存、窗外已选资源的按 ID 取回。行高与列数的取法列为 G-1135-05，T-01 证实。
- **F1135-02 → §5「冻结的视口输入」**：需求 12 项对页大小 50，整页预取为应失败的对照，两段与逐出由 V-06 覆盖。
- **F1135-03 → §5「版本接纳规则」与 V-05**。
- **新增风险与对应**：D-1134-08（服务拒绝不可捕获）→ 具名终态改走业务值，传输层失败的可观察性列为停止条件 2；D-1134-02（A2Vue `double free`）→ G-1135-04 重测 029 基线；PLAN-126 明确排除远程取数且 Vue 不窗口化 → 视口来源是本计划新增接缝，不复用其数据路径。
- 本稿零代码、零运行验收；AC-01～06 未执行。

### 2026-11-27 work · T-01（部分完成，基线红待裁定）

`stage: work | plan_id: PLAN-1135 | plan_revision: 2 | outcome: blocked（T-01 余项与 T-03/T-04 实窗）| worktree_path: D:/autostack/.wt/lang-1135/{auto-lang,auto-ui,auto-web,auto-down} | branch: plan-1135-dev（auto-lang、auto-ui）；auto-web、auto-down detached 只读 | base_commit: auto-lang 8a61741ae / auto-ui 882df947 / auto-web 5d97406 / auto-down 456c86a | code_commit: -（两仓零改动）| dependency_revisions: 同 base | task_ids: T-01（G-1135-01/02/03/05/06 读码完成；G-1135-04 实测红；旧 VM 与 A2Vue 基线未测）| evidence: D:/autostack/plan-artifacts/plan-1135/t01/ | blockers: §10 D-1135-3 | next_responsible_role: user（裁定 D-1135-3）；work 同时继续 T-02`

**本会话测试**：无。只运行了主检出与 `fix-prep-118` 树里现成的窗口夹具二进制做基线（各 <5 s，退出 4），未构建、未跑测试套件；本工作树的 `ace_node_desktop_window` 构建在后台进行。新增用例：无。

**r2 勘误**：§4 的 AutoWeb 基面应为 `5d97406`（r2 写的 `0cfc7c78` 是旧值）。SD-03 的落点待修订：VList 规范只覆盖旧 VM 车道，受检 AV 与 Vue 的视口接缝更适合落 `auto-ui/docs/specs/runtime/ace-package-widgets.md`；随 D-1135-3 的裁定一并出 r3。

### 2026-11-27 work · T-02（查询服务与两个适配器完成，产品接线待裁定）

`stage: work | plan_id: PLAN-1135 | plan_revision: 2 | outcome: blocked（T-01 余项、T-02 余项与 T-03 待 D-1135-3、D-1135-4）| worktree_path: D:/autostack/.wt/lang-1135/{auto-lang,auto-ui,auto-web,auto-down} | branch: plan-1135-dev（auto-lang、auto-ui）| base_commit: auto-lang 8a61741ae / auto-ui 882df947 | code_commit: auto-lang bc30dcee8、8f7a5962f / auto-ui adf82031 | dependency_revisions: auto-web 5d97406、auto-down 456c86a（detached 只读）| task_ids: T-02（服务侧完成；029 `api.at` 声明未做）| evidence: D:/autostack/plan-artifacts/plan-1135/t01/ | blockers: §10 D-1135-3、D-1135-4 | next_responsible_role: user`

**交付**。

- auto-lang `crates/auto-media-core/src/photo_service/photo_query.rs`：有序索引（同 mtime 保持列表原序）、筛选先于范围、窗口与邻居读、按注册/查询/数据集版本绑定的快照、每根 8 个目录的索引缓存与计数。
- auto-ui `back_proxy/photo_query.rs`：两个端点的 JSON 臂，具名终态走 HTTP 200；回环代理的照片臂与受检桌面的进程内会话（`native_json` 在进 VM 会话之前）进同一个服务；`register_checked_photos`、`open_checked_file_session`、`photo_query_stats` 等接线入口。
- 生成客户端的绑定单测：嵌套记录请求体按形参名 `req` 投递，单层 `~PhotoWindow`。
- **没有改 029 的任何源**（D-1135-4）。

**测试抓到并修掉的三处缺陷**：① 降序位置表曾是升序直接反转，同 mtime 的次序被颠倒；② 索引缓存对同目录的旧版本条目只追加不替换，版本变化后每次读都重建；③ 空串快照被当成已接纳的版本，首读即报 `stale_snapshot`。

**本会话测试**（debug，`CARGO_INCREMENTAL=0`）：

| 模块 / 实际范围 | 结果与执行/排除数 | 准备 | 运行 | 总墙钟 |
|---|---|---|---|---|
| auto-lang `cargo test -p auto-media-core --lib photo`（6 新 + 12 既有） | 18/18 | 首次 24 s，其后 2–3 s | 0.05 s | ≤27 s |
| auto-lang `cargo t auto-media-core`（固定组） | PASS，执行 62，准备/执行退出码 0 | 组内 | — | 49.9 s |
| auto-ui `--test plan1135_photo_window`（新 2 例） | 2/2；连跑 5 轮 5/5（每轮 0.65–0.69 s） | 80 s（含 lib 重建） | 0.64 s | 约 1.5 min |
| auto-ui `--lib -E test(plan1135_photo_window_client)`（新 1 例） | 1/1，热跑 3 次 | 200 s（lib 测试二进制） | 0.12 s | 约 4 min |
| auto-ui `--lib -E 'test(back_proxy) \| test(plan1135_photo_window_client)'` | 3/3（2 既有 + 1 新） | 同上 | 首例各 14.8 s（二进制冷启动，同批既有两例同为 14.8 s） | — |
| auto-ui `--test plan1134_kill_gate_topologies --test plan114_file_session --test plan117_viewer_backend` | 9 执行 / 7 过 / 2 败 | 8 s | 2.3 s | 约 10 s |
| master 对照：detached auto-ui `882df947` + auto-lang `8a61741ae`，`--test plan117_viewer_backend` | 4 执行 / 2 过 / 2 败，与上同两条 | 254 s | 2.3 s | 约 4.5 min；对照树已删 |
| auto-ui-tools `--features ace-vue --test plan124_ace_vue_routes`（既有 3 例，029 基线） | 3 执行 / 2 过 / 1 败（029 用例） | 167 s | 1.9 s | 约 3 min |
| master 对照：同上纯 master，`--test plan124_ace_vue_routes` | 3 执行 / 2 过 / 1 败，同一用例同一诊断 | 332 s | 1.9 s | 约 5.5 min；对照树已删 |

`plan117_viewer_backend` 的两条红是 master 既有：031 的源对 `back.api` 的返回值直接 `.len()`/`.clone()`，而 PLAN-1134 把客户端改成了 `~T`；纯 master 对照同红，与本计划改动无关。

**新增用例**：

| 用例 | 行为与判据 | 实测 |
|---|---|---|
| `photo_service::photo_query::tests::window_filters_sorts_then_slices` | 70 张：降序首页、升序尾页、筛选先于范围、空结果对照独立预期 | 6 例合计 0.05 s，未逐例计时，以整文件封顶 |
| `…::equal_mtimes_keep_the_listing_order_in_both_directions` | 同 mtime 两个方向都保持列表原序 | 同上 |
| `…::refusals_are_named_and_carry_no_items` | 四种范围越界、超长搜索、五种非法目录、无授权根，各自具名且不带条目 | 同上 |
| `…::snapshot_binds_registration_query_and_version` | 同快照续读、跨查询/排序/注册/畸形/超长拒绝、目录变化后作废并重建 | 同上 |
| `…::hot_reads_never_relist_and_old_directories_are_evicted` | 24 次读只列一次；9 个目录挤掉最早的 | 同上 |
| `…::neighbors_walk_the_ordered_result` | 邻接、端点为空、未知 id 与被筛掉的 id 为 `not_found` | 同上 |
| `plan1135_photo_window::both_adapters_answer_the_same_ordered_windows` | 两适配器 23 条响应去快照后逐字节相同；merged 零回环、split 真回环；各自只列一次目录 | 0.41–0.88 s |
| `plan1135_photo_window::snapshots_bind_registration_query_and_version_in_both_adapters` | 快照的五条规则在两适配器下成立，每个数据集版本只列一次 | 0.33–0.64 s |
| `ui::ace_back_api::…::plan1135_photo_window_client_posts_the_nested_record_by_parameter_name` | 生成客户端的签名、请求体包装、路径与单层 `~T` | 热跑 0.11–0.13 s；冷启动首轮 14.8 s（二进制整体，非本例） |

Linux/WSL 用例：本范围不涉及。未跑：受影响的 `asset_browser_component`、`plan126_vlist`、`plan124_*`、`plan1134_*` 其余文件，以及 auto-ui 的统一并集（按纪律留到代码冻结后）。

**占用与磁盘**。期间机器上另有 PLAN-1142（`prepare-gen1`）与 `scape-013`（`--test autoscape_session_recovery`）的定向任务在跑；本会话只跑上述定向范围，未启动统一回归。D: 从 67 GB 空闲降到 49 GB（两棵实施树的 target）。

**T-01 补测**。受检 A2Vue 的 029 生成基线在本记录的测试表末两行：红，纯 master 同红。至此 029 的两条受检车道在 master 上都没有基线（§10 D-1135-3）。旧 VM 车道仍未测。

**待裁定**。D-1135-3 与 D-1135-4 已向用户提出，尚未答复；未裁定前不改 029 的任何源、不动 ace-core 的 A 类面。T-01 余项、T-02 余项与 T-03 均据此顺延。

### 2026-11-27 work · 裁定落定，T-03 S1 交付

`stage: work | plan_id: PLAN-1135 | plan_revision: 2 | outcome: pass（本切片）| code_commit: auto-ui c9a21f07 / auto-lang 3687af61f | task_ids: T-02 余项（启动器与夹具登记）、T-03 S1 | next: T-03 S2（协议见 §4「T-03 入口」）`

- **裁定**：D-1135-3 ①（等 PLAN-131）、D-1135-4 ①（029 前端双路径），记在 §10 各条下。上一段的「尚未答复」已过时。
- **启动器登记**（auto-ui `c9a21f07`）：`prepare_checked_back_topology` 两个分支与窗口夹具都登记照片根，根取 `AUTO_PHOTO_ROOT`。构建须带 `--locked`（不带时夹具构建报 `native_dock::Size` 不是 `Copy`，未深究）。
- **S1**（auto-lang `3687af61f`）：见 §4。只改识别与暴露，没有语法变更，不触 grammar-id。

| 模块 / 实际范围 | 结果与执行/排除数 | 准备 | 运行 |
|---|---|---|---|
| auto-ui-tools `--features ace-vue --lib -E test(plan1134_launcher_tests)` | 4/4（3 既有 + 1 新） | 72 s | 0.045 s |
| auto-ui `--test plan1135_photo_window` 复跑 | 2/2 | — | 0.66 s |
| auto-lang ACE `cargo test -p ace-core --test conformance plan1135_viewport_binding` | 3/3，连跑 3 轮 | 39 s（ACE 工作树首次构建） | 0.05 s |
| 同上 `plan1134_age` 邻域 | 9/9 | — | 0.12 s |

新增用例：`plan1134_launcher_tests::photo_window_reads_are_registered_in_both_topologies`（split 经真实回环、merged 经进程内会话各取回一个窗口，0.037 s）；`plan1135_viewport_binding::{names_a_str_handler, keeps_its_named_refusals, widgets_without_the_binding_expose_no_viewport_handler}`（合计 0.05 s）。

写夹具时顺带确认：包面不接受 `model { n = 0 }`（裸整数字面量的默认类型，与 029 `--project` 的首错同族），去掉 model 即过。这是 master 既有的另一个面，未动。

### 2026-11-28 work · F-05/F-06：窗口答案改由独立事件裁决（包 owner 续跑没有读依赖失效）

**车道事实（实测 + 代码定位）**：

- `WidgetSession::resume_parked_event`（auto-lang `experimental/ace/crates/av/src/age_package/live_session.rs:1051`）
  结算续跑事件的方式是**字段级冲突**：挂起期间被别的事件改过、且本事件也写了的字段保留并发者的值，
  其余字段按本事件的帧提交。源码注释具名「不区分读依赖被改的 `stale`」——`take_stale` 只在
  `ComponentEventSession`（会话路径）上，包 owner 路径没有它。
- 因此「旧回包在新意图之后仍落地」：扣住 A（无过滤查询，`search:""` 到达闸门）→ 换搜索词
  （数据源 `want_seq` 1→2；`need` 的值没变，故不算并发写）→ 放行 A → A 的窗口被采纳
  （`st_total`=70、`need=false`、页面停在旧结果），新查询再也没有请求；冲突只落在 `status_label`。
  A 字面意义上是「最后到达」的，这正是不该发布的那一个。
- 定时器在实例有在途 http 时**照常派发**（`dispatch_due_timer` 的 `http_work` 判定不覆盖页面请求线程）：
  守卫可以在请求在途时计数；同一实例的窗口请求仍由「守卫只在需要时派发发送」串行化。

**页面结构（029 `app.at`）——三个事件分层，答案不在挂起事件里裁决**：

| 事件 | 节奏 | 职责 |
|---|---|---|
| `WinCheck`（守卫） | 40 ms，`when: .win_busy` | 计数单调；第 1 个 tick 与每 15 个 tick（600 ms）放一次发送；45 个 tick（1.8 s）→ `store.GiveUp()`（窗口留错误，下一次操作重试）；无待办即收工 |
| `WinSend`（发送） | 20 ms，`when: .win_due` | 只发一次请求，并把回包放进 `win_answer`/`win_answer_seq`/`win_answer_ready`；自己绝不裁决 |
| `WinTake`（裁决） | 20 ms，`when: .win_answer_ready` | 从**当前**状态裁决：请求号仍是数据源的 → `Adopt`（版本被拒则同事件内重取）；不是 → 零发布并 `Refresh` + `Range` 按当前查询重取 |

投递字段只由挂起事件写、裁决只看当前状态，所以正确性不依赖车道是否实现 `stale`：
一个已被取代的应答在裁决处被丢弃，页面显示的一直是当前查询的结果。

**数据源**：`Again` 改为 `GiveUp`（`need=false`、`status="error"`）；`attempts`/`Failed` 保留给
可捕获失败的其他车道。

**结果**：有效在途恒 1（计划界 2）；同一实例的窗口请求串行；被取代的意图合并成一次请求
（三个意图 → 两次到达，第二次请求体带最新查询）；旧应答零发布。

## 10. 待澄清事项

### D-1135-1 · 收藏夹是否走服务端窗口

收藏记录已整份驻留在应用 Storage（跨目录聚合，带完整元数据）。默认取向：收藏夹继续在前端过滤排序与分页，目录视图走服务端窗口。理由是这完整保留现有持久化与跨目录语义，且不必在请求里传 ID 清单。代价是收藏夹不享有窗口化，规模验收只覆盖目录视图（§1 已写明）。若用户要求收藏夹也走服务端，需要定 ID 清单的请求上限，届时修订 §5。

### D-1135-3 · 029 在 master 的受检宿主里装不进去，归属在 AutoUI PLAN-131（2026-11-27，T-01）

**事实**。标准窗口夹具 `ace_node_desktop_window`（主检出 master 构建，06:41，晚于 `882df947`）对原 029 两条入口都退出 4：`--source` 停在 `verify.type-mismatch: asset_browser::asset_browser:103:31: owned clone requires the same owned source and result type`（`disabled: .locked`，一个 bool 属性），`--project` 停在 `source.syntax: expected fn, found widget`。证据 `plan-artifacts/plan-1135/t01/baseline-029-{source,merged}.log`（装载失败，没有证据 JSON）。

受检 A2Vue 同样红：`cargo nextest run -p auto-ui-tools --features ace-vue --test plan124_ace_vue_routes` 的 029 用例在纯 master 对照树（auto-ui `882df947` + auto-lang `8a61741ae`）上以同一诊断失败（`control-master-plan124Vue.raw`）。该文件另两条用例通过。

**归属**。Iced 首错：AutoUI 的在途 [PLAN-131](../../../auto-ui/docs/plans/131-w1-av-missing-row-receipts.md) 已把 029 列入「不能复现的 11 例」，首错逐字相同，归 A 类「列表 owned clone 类型不一」，定位点就是 `packages/asset-browser/asset_browser.at:103:31`；并注明 PLAN-117 的 029 Iced 证据来自「窗口探针（源曾改）」。PLAN-131 的 auto-lang 分支 `plan-131-dev` 正在改同一处 `resolve.rs`，其纪律是先报裁定再修。A2Vue 首错落在 ace-core 的 `widget:context` 严格形状门（`age_package/widget_runtime.rs::context_handler`）对 `collection_view` 的判定，PLAN-131 的台账里没有这一条，归属未定。

**影响**。AC-02、AC-03 的 AV/Iced 腿和 A2Vue 腿都没有基线，V-02、V-03 的实窗与 V-04 的产品段无法区分本计划的改动与既有红。T-02（查询服务与两个适配器）和宿主侧接缝不依赖 029 装载，可以先行。

**选项**：

- **① 等 PLAN-131 关掉 A 类后在本计划复测（推荐）**。本计划先做 T-02 与不依赖 029 的接缝，T-03 的产品接线顺延。两个计划不改同一处编译器代码。
- **② 授权本计划内修 A 类首错**。更快，但与 PLAN-131 的 auto-lang 改面重叠，需要两边协调，且违背该计划「先报裁定再修」的现行纪律。
- **③ 把 029 的受检 Iced 腿改为具名依赖**。等于缩 AC-02，不推荐。

未裁定前本计划不动 `resolve.rs`/`verify.rs` 的 A 类面。

> **已裁定（2026-11-27，用户选定 ①）**：等 PLAN-131 关掉 A 类后在本计划复测。未复测绿之前本计划不动 `resolve.rs`/`verify.rs` 的 A 类面与 `widget:context` 门；T-03 里依赖 029 装载的产品接线顺延，不依赖 029 装载的部分照做。

### D-1135-4 · 029 旧产品车道的照片路由在 auto-man，前端改用窗口客户端会让它们失去相册（2026-11-27，T-02）

**事实（读码）**。

- auto-ui 的回环代理能登记原生照片臂（`NativePhotoApp`），但树内没有任何生产路径给它登记：`LaunchSpec.photo_root` 从未被赋值，`BackProxyConfig.native_photos` 只有测试在填。
- `/api/photos/scan|thumb|full` 的生成式实现在 auto-man 的 api_gen（`auto-man/crates/auto-man-runtime/src/pac.rs`；产物如 `examples/ui/029-photo-gallery/rust-workspace/*-back/src/main.rs`）。PLAN-117 的浏览器腿是对「生成的 Rust 后端」与「原生照片代理」验的。
- 未实测：旧 VM 车道（`auto run -r vm`）下 029 的照片请求由谁应答。

**影响**。T-02 的两个端点今天只有 auto-ui 的两个适配器能应答。029 的 `src/back/api.at` 一旦声明这两个端点、前端改用生成客户端：

- 旧 Vue + 生成 Rust 后端：生成的后端会把 `api.at` 里的占位实现原样编出来，相册变成「unavailable」。补齐要改 auto-man，超出仓集。
- 旧 VM 车道：同上，除非它的请求也经过能登记照片臂的代理。
- 既有产品门 `tests/product/verify_asset_picker.py`（native 与 Vue 两档都含 029 的真实扫描、查看器、收藏、目录导航）会红。

所以本计划**没有动 029 的 `api.at`**，T-02 的合同用测试内的端点声明验证。

**选项**：

- **① 029 前端双路径**。受检两车道走窗口客户端；旧车道保留现有 scan 路径，按车道分支。不改 auto-man，既有产品门保持绿。代价是 029 里并存两套取数逻辑，且要先证实 `.at` 能可靠区分车道（`Env.track()` 在受检车道的取值未测）。
- **② auto-man 的 api_gen 补齐原生的窗口与邻居路由**。单一数据路径，但仓集要加 auto-man，需要另行授权与计划；落主前 029 的旧车道没有窗口读。
- **③ 把 029 旧车道的相册功能具名移出本期**。等于改兼容承诺并豁免上述产品门的 029 段，不推荐。


> **已裁定（2026-11-27，用户选定 ①）**：029 前端双路径。受检两车道走窗口客户端，旧车道保留现有 scan 路径，在 `.at` 里按车道分支；不改 auto-man，`verify_asset_picker` 产品门的 029 段保持原判据。车道判别方式先实测再定。

### D-1135-2 · 索引缓存与数据集版本指纹

缓存上限（候选每应用 8 个目录）与版本指纹（候选目录元数据）都是待实测的机制，T-02 冻结。指纹若对原地修改不敏感（Windows 目录 mtime 不随文件内容修改变化），则「文件被改写」不触发快照失效，只有增删改名触发；该边界会写入 SD-01。

**T-02 实测补记（2026-11-27）**：这条已成事实。数据集版本取目录 mtime，`plan1135_photo_window` 的快照用例因此每轮必须新增一个文件（原样重写同一个文件不改变目录、不使快照失效）。即**原地改写照片不会让已接纳版本失效**，排序键可能停在旧值；增、删、改名会。SD-01 按此写。

### 2026-11-28 work · D-1135-4 ②，029 窗口化页面在受检车道装载并运行

`stage: work | plan_id: PLAN-1135 | plan_revision: 2 | outcome: pass（页面逻辑层）| code_commit: auto-ui ccf3579a / auto-lang 3be0cf718 | task_ids: T-03 余项（029 页面运行时）| next: T-04（等 PLAN-131）、T-05`

真因与处置见 §4「D-1135-4 ②」。命令均在各自工作树内、`--locked`、`CARGO_INCREMENTAL=0`；auto-ui 带 `--features ace-bridge`。

| 模块 / 实际范围 | 结果与执行/排除数 | 准备（含冷编译） | 运行 |
|---|---|---|---|
| auto-ui `--test plan1135_gallery_runtime`（新，merged + split） | 2/2 | 54 s | 10.1 s（单例 4.4 s / 5.5 s，其中装载 3.1 s / 4.3 s）；另两轮 8.1 s、9.5 s |
| auto-ui `--test plan1135_gallery_store`（补 `At` 用例） | 6/6 | 8 s | 2.2 s |
| auto-ui `--test plan1135_photo_window`（邻居应答形状改为 `""`/`0`） | 2/2 | 39 s | 1.0 s |
| auto-ui `--test plan1135_viewport_seam` / `plan1135_viewport_chrome`（未改，回归） | 3/3、2/2 | — | 0.33 s / 0.37 s |
| auto-ui `--lib plan1135`（含按标量签名更新的生成客户端用例） | 5/5 | 84 s | 0.06 s |
| auto-ui-tools `--all-features photo_window`（启动器两拓扑登记，未改） | 1/1 | 110 s | 0.02 s |
| auto-lang ACE `cargo test -p ace-core --test conformance store` / `duplicate`（绑定器修复的邻域） | 51/51、21/21 | 7 s | 0.66 s / 0.15 s |

- **首次红与环境归因**：本段之前该用例两次红，都是用例自身的问题，不是产品代码：用例开头的串行锁与装载函数里的同一把锁互锁；点击脚本装在第 1 拍而拍号已过；照片 token id 用了不带扩展名的标题去算（服务的 id 是相对路径的哈希）。修正后三轮全过。
- **排除**：浏览器档（`AUTO_UI_ACE_WEB_E2E=1`）本轮未开；真实 CollectionView 与 029 整页的受检装载仍由门 A/B 挡着。
- **未验**：旧 VM 车道运行时（029 旧 VM 基线在 master 上红，见 §4 基线段）；T-04 规模验收。


### 2026-11-28 work · D-1135-4 ③，整页重新定因、规模档、旧 VM 基线

`stage: work | plan_id: PLAN-1135 | plan_revision: 2 | outcome: pass（页面逻辑层三项）/ blocked（029 整页受检装载）| code_commit: auto-ui b17f47be、e2261e5a、07dfd38f | task_ids: T-03 余项、T-04 的页面逻辑层规模 | next: T-04（等 PLAN-131 与 D-1135-11/12）、T-05`

详见 §4「D-1135-4 ③」。

| 模块 / 实际范围 | 结果与执行/排除数 | 准备 | 运行 |
|---|---|---|---|
| auto-ui `--test plan1135_gallery_runtime`（默认档，回归） | 2/2，1 规模例忽略 | 13 s | 9.1 s |
| 同上 `plan1135_gallery_page_holds_at_scale --ignored`，`P1135_SCALE=1000` | 1/1（两拓扑） | — | 10.7 s |
| 同上，`P1135_SCALE=10000` | 1/1（两拓扑） | — | 22.5 s |
| auto-ui `--test plan1135_gallery_store` / `plan1135_photo_window`（未改，回归） | 6/6、2/2 | 12 s、5 s | 1.8 s、1.0 s |
| auto-ui `verify_asset_picker.py --backend native`（本计划版本） | 27 过 / 1 败 / 3 未跑 | 工具构建 1 次 | 604 s |
| 同上（对照：master 页面 + 仅 json 替换） | 28 过 / 1 败 / 3 未跑 | — | 486 s |

- **首次红**：规模档 10,000 项一次（用例期望模型的并列次序，已修）；产品门的 1 败为 master 既有（对照同红，D-1135-13）。
- **探针**：`plan-artifacts/plan-1135/t01/{mk_page.py, arms.py, bisect_arms.py, bisect_stmt.py, base.at, h_base.at}`，产品门输出 `gate-asset-picker-{fix,base}/`。临时用例 `p1135_probe` 与工作树里的 `examples/ui/zz-p1135-probe` 已删除。
- **未验**：029 整页受检装载（D-1135-11/12）；真实 CollectionView 窗口化运行时（T-04）；旧 VM 上「选中 → 查看器」之后的 3 条腿（被 master 既有的那一败挡住）。


### 2026-11-28 work · D-1135-3 落定，真实 CollectionView 在两条受检车道上运行

`stage: work | plan_id: PLAN-1135 | plan_revision: 2 | outcome: pass（真实组件窗口化）/ blocked（A2Vue 键盘、029 整页）| code_commit: auto-lang c75c44458、auto-ui daadad37、fd47d761、6e153a22 | task_ids: T-03 余项（门 A/B 的解除）、T-04 的真实组件部分 | next: T-05`

详见 §4「D-1135-3 落定」。

| 模块 / 实际范围 | 结果与执行/排除数 | 准备 | 运行 |
|---|---|---|---|
| auto-ui `--test plan1135_collection_seam`（新，真实 CollectionView，Iced） | 2/2 | 18 s | 7.5 s |
| auto-ui `--test plan1135_collection_chrome`（新，真实 CollectionView，A2Vue；浏览器档 `AUTO_UI_ACE_WEB_E2E=1`） | 2/2（生成 1 + 浏览器 1；浏览器例的键盘步为已报告项） | 14 s | 12.5 s |
| auto-ui `--test plan1135_viewport_seam` / `plan1135_viewport_chrome`（替身，未改，回归） | 3/3、2/2 | — | 0.4 s / 1.9 s |
| auto-ui `--test plan1135_gallery_runtime`（回归） | 2/2，1 规模例忽略 | 15 s | 12.1 s |
| 对齐后回归：`plan1135_gallery_store`、`plan1135_photo_window`、`--lib plan1135` | 6/6、2/2、5/5 | — | 1.8 s、1.0 s、0.06 s |
| auto-lang ACE `conformance context` / `widget` / `plan1135` | 11/11、25/25、3/3 | — | 0.09 s、0.15 s、0.06 s |

- **首次红**：两组新用例共红过六次，全部是用例期望或宿主页的写法（见 §4），逐条改正后通过；组件源只改了上面第 2 条。
- **排除**：浏览器档不在日常集里；Iced 的真实窗口（鼠标滚动、焦点呈现）本轮未开。
- **未验**：A2Vue 键盘导航（D-1135-15）；029 整页受检装载（D-1135-11、D-1135-12）。

### 2026-11-28 review · T-05 首轮（实现会话内复核）

`stage: review | review_scope: final | reviewer_identity/limitations: 实现会话内复核，无独立上下文；结论从提交、代码与原始输出重建，不采信执行叙述 | plan_id: PLAN-1135 | plan_revision: 2 | outcome: needs_fix（含具名阻塞项）| worktree_path: D:/autostack/.wt/lang-1135/{auto-lang,auto-ui} | branch: plan-1135-dev | reviewed_commit: auto-ui 6e153a22（修复后 e36979be）、auto-lang c75c44458 | base_commit: auto-ui 5852f7b34（= master）、auto-lang 3c4f053adb（master 已前进到 f8a40e0dcfb3，未再对齐）| dependency_revisions: AutoWeb 5d97406、AutoDown 456c86a | spec_inputs: SD-01～03 候选（§5），尚未落规范 | findings: F-01～F-07 | next: work`

**独立性说明**：本条复核在实现会话里完成。为弥补，验收证据只取测试二进制的原始输出与提交内容；逐例耗时是直接运行测试二进制逐例测得的。

**新增用例逐例耗时**（auto-ui，`--features ace-bridge`，直接运行测试二进制，`--exact --test-threads=1`；浏览器档 `AUTO_UI_ACE_WEB_E2E=1`）：

| 用例 | 耗时 | 用例 | 耗时 |
|---|---|---|---|
| collection_seam × 2 | 2.80 s / 2.88 s | gallery_store × 6 | 0.00–0.58 s |
| collection_chrome（生成） | 1.36 s | photo_window × 2 | 0.62 s / 0.38 s |
| collection_chrome（浏览器） | **11.63 s → 5.1–6.6 s**（F-01） | viewport_seam × 3 | 0.20–0.24 s |
| gallery_runtime × 2 | 4.81 s / 5.59 s | viewport_chrome（替身，浏览器） | 2.35 s |
| gallery_runtime 规模例 | 默认忽略（`P1135_SCALE`） | | |

**验收证据表**：

| AC | 子项 | 结论 | 证据 / 缺口 |
|---|---|---|---|
| AC-01 | 两种适配器的有序区间、总数、跳页、四种具名拒绝、未授权无数据、快照绑定 | pass | `plan1135_photo_window` 2/2，服务单元测试 6 |
| AC-02 | **原 029 在 AV/Iced merged 与受检 A2Vue split 中通过视口取窗口（V-02）** | **fail（阻塞）** | 029 整页在两条受检车道都装不进去：D-1135-11（AV 所有权分析冻结预算）、D-1135-12（记录字面量里的中文字符串）。两条都不在本计划授权面内。替代证据：页面逻辑拼接运行时（`plan1135_gallery_runtime`，两拓扑 2/2）；真实 CollectionView 两车道 |
| AC-02 | 首屏请求远小于页大小 | pass | 50 项页请求 7 项；100 项页请求 27 项 |
| AC-02 | 滚动、跳页 | pass（页面逻辑层 + 真实组件） | 往下游翻页 `(24 项 @ 34)`；真实组件滚动后请求 `[11,30)` |
| AC-02 | 筛选、目录切换守住原交互 | **partial** | 只有数据源单元测试覆盖查询切换；运行时没有点过搜索与换目录 |
| AC-02 | 变列 | pass（真实组件） | 一列 / 三列的请求区间与实际网格一致，两车道 |
| AC-02 | 键盘越窗 | **partial** | Iced pass（End → 页尾，Home → 页首）；A2Vue fail（D-1135-15） |
| AC-02 | 旧窗口逐出后已选与预览资源仍可操作 | partial | 窗口外按 id 取到并进入查看器 pass；逐出后预览未单独点过 |
| AC-02 | 旧绑定被拒（V-06） | **fail（未做）** | 计划要求的 `plan1135_collection_window.rs` 不存在；300 项累计逐出、两段请求各 ≤64 均无用例 |
| AC-03 | 慢回包 / 卸载 / 失效 / 失败后重试（V-03） | **partial** | 数据源层：迟到旧应答零发布、过期版本重试、失败不清空其它窗口（单元 6 例）；服务层 V-05 pass。**真实车道上的延迟回包交错与页面卸载未执行** |
| AC-03 | 原 029 预览、收藏与失败恢复通过 | **fail（master 既有）** | 旧 VM 产品门「选择 → 查看器」红（D-1135-13），对照同红；受检车道整页跑不起来 |
| AC-04 | 单回包 ≤64 | pass | 服务常量与用例 |
| AC-04 | 有效在途 ≤2、每实例目录照片缓存 ≤192 | **partial** | 在途上限是车道既有性质，本计划没有断言它；≤192 的缓存上限没有用例 |
| AC-04 | 两规模热查询相同、远端页读取无重扫 | partial | 页面逻辑层 1,000 / 10,000 项两拓扑通过；`list_directory` 调用数、冷扫描与热读行数、响应字节、分段耗时的量化没有记录（V-04 要求真实 029） |
| AC-05 | 本条 | 进行中 | 见本记录 |

**发现**：

| ID | 严重度 | 类别 | 内容 | 最小复现 / 关闭条件 |
|---|---|---|---|---|
| F-01 | 中（已修） | 收尾缺陷 | `plan1135_the_real_collection_view_runs_in_chromium` 单例 11.63 s，超过 10 s 上限：已报告的键盘步等满 8 s 超时 | 已缩短为 1.5 s，auto-ui `e36979be`；复测 5.1–6.6 s |
| F-02 | 高 | 原始需求缺口 | V-02：原 029 没有在两条受检车道上运行 | **阻塞于 D-1135-11、D-1135-12**；关闭条件：029 整页在两车道装载并跑完 V-02 的判据 |
| F-03 | 高 | 原始需求缺口 | V-06 没有做：组件级用例（Home/End/方向键移入窗外、逐出后选择与预览、旧绑定被拒、两段请求各 ≤64、300 项累计后的逐出、缺省 prop 下既有用例不变） | 本计划内可做（Iced 无头投递接口 + 真实组件）；关闭条件：`plan1135_collection_seam` 扩出这些断言或新建 `plan1135_collection_window.rs` |
| F-04 | 中 | 原始需求缺口 | 运行时没有验证筛选与目录切换 | 本计划内可做（`plan1135_gallery_runtime` 加搜索与换目录两步） |
| F-05 | 中 | 原始需求缺口 | V-03：真实车道上的延迟回包交错、页面卸载、注入读取失败 | 需要延迟回包夹具；关闭条件：两拓扑各一组交错用例 |
| F-06 | 中 | 原始需求缺口 | V-04 的量化（`list_directory` 调用数、冷 / 热分段、响应字节、驻留）与在途 / 缓存上限的断言 | 本计划内可做到页面逻辑层与服务层；真实 029 部分随 F-02 |
| F-07 | 低 | 观察项 | 产品代码里有 6 处 `[P1135]` 诊断输出，全部由 `AUTO_UI_P1135_DIAG` 控制 | 保留为排障开关；合入前由终审确认是否留 |

**结论**：不能给 `reviewed`。AC-01 成立；AC-02～04 各有本计划内可补的缺口（F-03～F-06），以及一条不归本计划的阻塞（F-02）。按规程退回 work：先补 F-03、F-04、F-06 的页面逻辑层 / 服务层部分，再做 F-05；F-02 保持具名阻塞，不随本计划关闭。

### 2026-11-28 review · T-05 首轮的修复与受影响项复审

`stage: review | review_scope: final（受影响项）| reviewer_identity/limitations: 仍是实现会话内复核，无独立上下文 | plan_id: PLAN-1135 | plan_revision: 2 | outcome: needs_fix（余 1 条本计划内可做、1 条阻塞）| reviewed_commit: auto-ui 4692483a、auto-lang 7f5226f4 | base_commit: 同上轮 | findings: F-01、F-03、F-04 已关闭；F-05、F-06 部分关闭；F-02 保持阻塞 | next: work（F-05 余项）或用户裁定`

**修复提交**（均在计划分支）：

| 发现 | 提交 | 做了什么 | 复审证据 |
|---|---|---|---|
| F-01 | auto-ui `e36979be` | 已报告的键盘步等满 8 s 超时 → 1.5 s | 浏览器例 11.63 s → 5.1–6.6 s（逐例直测 3 轮） |
| F-03 | auto-ui `523b1427` | `plan1135_collection_seam` 新增 2 例：300 项逐段走查（每段 ≤64、覆盖全集、页面只持一段、逐出位置都是占位）；条目标识（当前的有效、已逐出的被拒）。无头宿主新增 `dispatch_child`（给子控件处理块传多个参数） | 4/4；单例 2.5 / 2.8 / 2.9 / 6.8 s |
| F-04 | auto-ui `ad3a6059`、`9e0bed9a` | `plan1135_gallery_runtime` 加搜索、清除搜索、换目录三步；走查拆成两例 / 拓扑，回环代理句柄随走查存活 | 4/4；单例 4.4–5.6 s；规模档 1,000 / 10,000 同样通过 |
| F-05（部分） | auto-ui `4692483a` | 真实 HTTP 上的两条：目录变化后带旧版本请求 → 服务拒 → **同一次点击内重试并采用新版本**；迟到旧应答零发布 | 两拓扑通过；单例 5.8–6.0 s |
| F-06（部分） | auto-lang `7f5226f4c` | 服务层两个规模档（默认忽略）：冷建索引 + 首窗口、70 次热读、列目录次数、取行数 | 见下表 |

**服务层分段量化**（auto-media-core，调试构建，本机；`cargo test -p auto-media-core scale_ -- --ignored`）：

| 规模 | 夹具 | 冷：列目录 + 建索引 + 首窗口 | 70 次热读合计 | 单次最慢 | 列目录次数 | 索引命中 |
|---|---|---|---|---|---|---|
| 1,000 | 0.30 s | 62 ms | 1.9 ms | 122 µs | 1 | 70 / 70 |
| 10,000 | 3.23 s | 819 ms | 5.8 ms | 234 µs | 1 | 70 / 70 |

- 两规模的 50 次窗口读取行数逐项相同（24 / 64 交替，按请求的 limit），邻居查询 20 次均 `ok`。断言已钉住：`listings_built == 1`、`index_hits == 70`、`hot × 20 < cold`。
- 页面逻辑层的规模走查（`P1135_SCALE`，两拓扑各两段）：1,000 项每段 5.3–6.4 s；10,000 项 6.1–8.9 s。

**首次红**（全部是用例自身的错，逐条改正后通过）：长页走查步长算错（余量造成相邻段重叠 6 项 → 改 11 行）；取实例 token 时取到了卡片的焦点 id；搜索步把命中数写死（每 7 张一张）；“带旧版本请求”那一步最初请求的是已覆盖区间，根本没发请求；拆分走查后回环代理句柄提前释放；三处期望没按目录大小计算。

**逐例耗时**（新增 / 变更用例，逐例直测）：`collection_seam` 2.5–6.8 s；`collection_chrome` 浏览器例 5.1–6.6 s；`gallery_runtime` 四例 4.4–6.0 s；语言侧两个规模例属默认忽略档，不计入日常。

**观察项**（不计入发现）：Iced 无头调试构建下，向含 300 个占位元素的帧投递一次要 0.35–0.55 s（发布帧的开销）；真实窗口里滚动时的投递频率是否受影响，要在真实窗口证据里看。

**复审后的验收证据表（变更行）**：

| AC | 子项 | 上轮 | 本轮 | 证据 |
|---|---|---|---|---|
| AC-02 | 筛选、目录切换守住原交互 | partial | **pass（页面逻辑层）** | 运行时搜索 10 命中 / 清除 / 换目录 3 项，两拓扑 |
| AC-02 | 旧窗口逐出后已选资源仍可操作、旧绑定被拒（V-06） | fail | **pass（Iced）** | `walks_a_long_page_in_segments`、`refuses_an_evicted_items_identity` |
| AC-02 | 两段请求各 ≤64、累计逐出 | 无 | **pass** | 同上 |
| AC-02 | 原 029 双端运行（V-02） | fail | **fail（阻塞）** | 不变：D-1135-11、D-1135-12 |
| AC-02 | 键盘越窗 | partial | partial | 不变：A2Vue D-1135-15 |
| AC-03 | 失效后重试 | partial | **pass** | 真实 HTTP：被拒 → 同一次点击内重试 |
| AC-03 | 旧结果零发布 | partial | **pass（页面逻辑层）** | 真实车道上迟到应答不改总数与版本 |
| AC-03 | 慢回包交错（V-03）、页面卸载 | partial | **partial** | 两个真实回包经延迟夹具交错、卸载时在途请求：未做 |
| AC-04 | 两规模热查询相同、远端页读取无重扫 | partial | **pass（服务层 + 页面逻辑层）** | 上表；真实 029 部分随 F-02 |
| AC-04 | 有效在途 ≤2、缓存 ≤192 | partial | partial | 按构造：页面每个事件最多发一个请求、重试在结算后才发；数据源只持一个窗口（≤64）。没有专门的断言 |

**余项**：

| ID | 状态 | 内容 |
|---|---|---|
| F-02 | 阻塞（不归本计划） | 029 整页在两条受检车道的装载：D-1135-11、D-1135-12 |
| F-05 余项 | 本计划内可做，需延迟回包夹具 | 两个真实回包交错；页面卸载时的在途请求 |
| F-07 | 待终审确认 | 产品代码里 6 处由 `AUTO_UI_P1135_DIAG` 控制的诊断输出 |

### 2026-11-28 work · F-05、F-06 补齐（事件分层后重测）

`stage: work | plan_id: PLAN-1135 | plan_revision: 3 | outcome: pass | code_commit: auto-ui e37dbcf6、4692483a、523b1427、ad3a6059、9e0bed9a；auto-lang 7f5226f4c、c75c44458 | task_ids: T-04 规模档复测、T-05 的 F-05/F-06 缺口 | next: T-05 终审`

| 套件 | 结果 | 逐例耗时（本机，`--features ace-bridge`，页面装载 3–5 s 计入） | 原始输出（在途路径，合并时随目录删除） |
|---|---|---|---|
| `--test plan1135_gallery_store` | **11/11** | 0.11 s、1.31–2.40 s | `plan-artifacts/plan-1135/t01/run14.log` |
| `--test plan1135_in_flight`（新） | **10/10** | 4.53、4.58、4.72、4.85、5.08、5.16、5.34、5.68、6.85、6.87 s | 同上 |
| `--test plan1135_gallery_runtime` | **8/8** | 6.23、6.46、6.58、6.72、6.84、7.11、7.17、7.20 s | 同上 + 缓存两例单跑 6.84 / 7.11 s |
| `--test plan1135_collection_seam` / `_chrome` / `viewport_*` / `photo_window` | **14/14** | 0.04–7.35 s | `run15.log` |
| `--example p1135_grid_on_the_data_source`（显式入口） | **rc=0，四项** | 两请求 merged 16.7 s / split 17.8 s；走过 300 项 114.8 s；按 id 钉住 12.9 s | `example_run.log` |
| 规模档 1,000（`P1135_SCALE=1000`，默认忽略） | **6/6** | 5.52–6.13 s | `scale1000.log` |
| 规模档 10,000（`P1135_SCALE=10000`，默认忽略） | **6/6** | 14.98–17.03 s | `scale10000.log` |
| 消费方 `plan1134_*` / `plan117_*` / `plan124_*`（auto-ui-runtime） | 44 run：**41 通过、3 红（master 同红）** | 0.2–3.4 s | `consumers_run3.log`；对照 `master_consumers.log` |
| 消费方 `asset_browser_component` / `collection_view_component`（auto-ui-tools） | **4/4** | 7.5 s 合计 | `tools_run2.log` |

- **master 基线对照**：`plan117_viewer_backend` 两例（`no builtin method len/clone on receiver type
  future` 装载 031-image-viewer）与 `plan124_routes::routed_blog_contract_uses_the_checked_app_backend`
  在主检出 `D:/autostack/auto-ui`（master）+ master auto-lang 上同样红，与本计划无关（D-1135-18）。
- **F-05 证据（两拓扑各一条，闸门扣住真实请求线程）**：
  - 被取代的应答：A 先到达并被扣住 → 换查询（意图提交、无请求）→ 放行 A → A 的窗口一项不进页面
    （总览/条目/偏移与之前逐项相同），随后第二次请求的请求体带 `"search":"旅行"`，采纳后
    `(ready, 70, 7@0)`；到达 2 次、完成 2 次、有效在途 1。
  - 意图合并：A 在途时再来两个意图（`want_seq` 1→2→3 各自提交、无请求）→ 放行 A → 只再发一次请求，
    请求体带最新查询（`"dir":"sub"`），结果 `(ready, 1, 1)`；到达 2 次。
  - 卸载：请求在途时关页面 → 请求线程照常结算（`in_flight` 0），`WinSend` 终态 `Closed`，
    关掉的页面没有发布任何东西。
  - 读取失败：闸门让该范围失败 → 事件以错误收场（两车道都不进页面 `catch`），已载入窗口与版本不动 →
    守卫在 600 ms 后自行重发同一范围并采纳（`(ready, 70, 54, 16)`）。
  - 给尽窗口：每次发送都失败 → 1.8 s 后 `status="error"`、窗口内容不动 → 下一次点击重取成功。
- **F-06 证据**：上表两例覆盖 16 段连续窗口（0→192）＋一张按 id 钉住的照片：每段断言
  `cache = 窗口项 + 钉住项 ≤ 192`，全程峰值 192，涨到上限时先丢远端（`offset + items = 198`，
  窗口 191 项 + 1 张钉住）；有效在途峰值 1（界 2，见上条合并用例）。
- **首次红（全部为本轮实现/用例之误，逐条改正）**：闸门扣住期间 `press` 等的是全局在途而不是闸门到达；
  事件台账在派发时就占一行，用它判「事件已提交」会提前返回；`win_intent` 镜像写在未读字段上被死代码消除，
  探针取不到值；守卫的首次发送窗口算成第 15 个 tick（漏了第 1 个）；单行 scaffold 分支漏加 `win_busy`；
  `st_need` 是 Bool 而非 Int。全部改正后复跑通过。
- **未验 / 保留**：029 整页受检运行与产品级计量（D-1135-11/12，具名延后）；A2Vue 键盘导航（D-1135-15）；
  Iced 真实窗口里的滚动与焦点呈现（D-1135-14）。

### 2026-11-28 review · T-05 终审（轮 3）

`stage: review | review_scope: final | reviewer_identity/limitations: 实现会话内复核，无独立上下文；证据只取提交、代码与原始输出 | plan_id: PLAN-1135 | plan_revision: 3 | outcome: pass（含具名延后）| worktree_path: D:/autostack/.wt/lang-1135/{auto-lang,auto-ui} | branch: plan-1135-dev | reviewed_commit: auto-ui e37dbcf6（auto-lang 7f5226f4c）| base_commit: auto-ui 5852f7b34、auto-lang 3c4f053adb | dependency_revisions: AutoWeb 5d97406、AutoDown 456c86a | findings: F-01/F-03/F-04 关闭（上轮）；F-05/F-06 本轮关闭；F-02 具名延后；F-07 决定保留 | next: T-06`

**清单核对**（逐条对代码/原始输出，不采信叙述）：

| AC | 判据 | 结论 | 证据 |
|---|---|---|---|
| AC-01 | 两适配器有序区间、总数、跳页、四种具名拒绝、未授权无数据、快照绑定 | pass | `plan1135_photo_window` 2/2；服务单测 6 |
| AC-02 | 首屏请求远小于页大小 | pass | 首次 `(0, 7)`；真实网格 `(7,71)+(71,100)` 合成一段 100 |
| AC-02 | 滚动 / 跳页 / 变列 / 键盘越窗 | pass（Iced）| `collection_seam` 5/5（含 300 项逐段、逐出拒绝）；Iced End/Home |
| AC-02 | 筛选、目录切换守住原交互 | pass | `gallery_runtime` 搜索 10 / 清除 / 换目录 3，两拓扑 |
| AC-02 | 逐出后已选与预览资源可操作 | pass | 窗口外按 id 取到进查看器；钉住项在窗口被丢后仍可按 id 读（`st_cache_count` 19 = 18 + 1） |
| AC-02 | 029 整页双端运行（V-02） | **具名延后** | D-1135-11、D-1135-12（r3 裁定） |
| AC-02 | 键盘越窗（A2Vue） | **具名延后** | D-1135-15 |
| AC-03 | 慢回包交错、卸载、失效、失败重试（V-03） | **pass** | `plan1135_in_flight` 10/10（两拓扑各五条：被取代应答、意图合并、卸载、失败重发、给尽窗口） |
| AC-03 | 目录变化后带旧版本请求 → 拒 → 重试 | pass | `gallery_runtime` `rereads_after_a_refused_version` 两拓扑 |
| AC-04 | 单回包 ≤64 | pass | 服务常量与分段用例（`asks_a_wide_need_in_segments`） |
| AC-04 | 有效在途峰值 ≤2 | **pass（实测 1）** | 意图合并用例：三次意图、两次到达、有效在途 1 |
| AC-04 | 每实例窗口缓存峰值 ≤192（含钉住） | **pass（实测恰好 192）** | `keeps_its_window_cache_within_the_bound` 两拓扑 |
| AC-04 | 两规模热查询相同、远端无重扫 | pass（服务层 + 页面逻辑层） | 服务 1,000 / 10,000 冷热与行数；页面规模档 6/6（1,000：5.5–6.1 s；10,000：15.0–17.0 s） |
| AC-05 | 本条 | 进行中 | 见本记录 |

**遗漏/延后/workaround 扫描**：没有未登记的推迟；页面里对车道缺口的绕行（投递 + 裁决两层）写在
§4 与 D-1135-16，属设计选择而非补丁；`AUTO_UI_P1135_DIAG` 控制的 6 处诊断（F-07）保留为走查开关，
默认不输出，已在 §4 的接缝小节与实现里注明。

**健康检查**：两仓 `cargo fmt` 干净（改动文件）；无未处理编译警告（`cargo check` 该包只有既有警告）；
产品代码没有裸调试输出；计划相关临时探针全部在 `plan-artifacts/plan-1135/t01`。


**原始输出折录**（`plan-artifacts/plan-1135/t01/` 随合并删除，下列为逐字节选）：

- 旧应答零发布的裁决（`run13.log`，merged；事件台账原文）：
  `[(1, "Go", "Ok"), (2..16, "WinCheck", "Ok"), (17, "WinSend", "Conflict([\"status_label\"])"), (18, "Find", "Ok")]`
  —— 挂起事件只提交了投递字段与 `Sent` 的写入，窗口数据由 `WinTake` 裁决；冲突只剩 `status_label`。
- 车道传输失败的原文（`run10.log`）：
  `widget entry ... did not succeed: Error { message: "http.client: gate: the read failed" }`（两拓扑一致，
  页面 `catch` 不执行）。
- 两次请求的请求体（`run13.log`，被取代用例）：
  `["/api/photos/window {\"dir\":\"\",\"search\":\"\",...\"limit\":7,\"snapshot\":\"\"}",
    "/api/photos/window {\"dir\":\"\",\"search\":\"旅行\",...\"limit\":7,\"snapshot\":\"\"}"]`
  —— 第二个请求带的是新查询（意图合并用例的第二次请求为 `\"dir\":\"sub\"`）。
- 服务层规模档（auto-lang `scale_` 两类，调试构建）：1,000 冷建索引 + 首窗口 62 ms、70 次热读 1.9 ms；
  10,000 相应 819 ms、5.8 ms；`listings_built == 1`、`index_hits == 70`（上轮记录，未变）。

**结论**：F-05、F-06 在计划内的范围关闭；F-02 与 A2Vue 键盘按 r3 裁定具名延后，不随本计划关闭。
可以进入 T-06（合并两仓、清理工作树与计划材料），计划状态转 `reviewed`。

### 2026-11-28 T-06 · 合并与收尾

- **合并**：auto-lang `cbbc45e47`（feat(ace)：照片窗口服务、受检视口绑定、两条 1135 语料）；
  auto-ui `bb1b3d7c`（feat(age)：029 窗口化相册与窗口化运行时证据）。两个分支都先合了 master。
- **合入后复核**（主检出）：auto-ui `--features ace-bridge -E 'binary(/plan1135_/)'` **43/43**；
  ACE `experimental/ace` 内 `-E 'test(/plan1135/)'` **5/5**；`auto-media-core` 照片窗口与两个规模档 **2/2**。
- **清理**：`wt-guard.ps1` 对 `lang-1135/{auto-lang,auto-ui,auto-down,auto-web}` 四棵树均 clean → 移除
  worktree 与 `plan-1135-dev` 分支（auto-ui 两棵树、auto-down/auto-web 两棵兄弟树），删除组目录
  `D:/autostack/.wt/lang-1135`；`plan-artifacts/plan-1135/`（47 MB / 226 个文件）合并即删，证据已折录于本文件 §9；
  `.retention/policy.json` 记为 `deleted-at-merge`。
- **计划状态**：`archived`（终态）。
