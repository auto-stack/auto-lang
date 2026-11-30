# ACE 组件事件会话（增量执行/事务/关闭）

> 来源：PLAN-1106（2026-11-20 交付，复审/交付身份见计划 §9，归档于
> `docs/plans/archive/1106-ase-incremental-event-sessions-and-replay-audit-repair.md`）。
> 本文件记录组件面**增量事件会话**的已验能力与边界（修复
> `D-ASE-1023-REPLAY`）；行为/窗口/隔离证据的历史见
> [ASE M0 交互会话](../ase/m0-interactive-sessions.md)。

## 能力（已验）

普通 Node 源经共同 Schema 投影与**唯一 verify** 一次编译为**可保留事件
程序**；每个应用/实例 = 一个独立**会话**（独立全局 cell 状态根，共享已验
代码 `Arc`）；每个被接纳的事件 = 恰一次目标 handler 真实派发；状态读取 =
cell 纯观察（零派发）；关闭 = 释放状态根。

### 编译入口（`ace-core` `source::age_component`）

- `compile_component_event_program(src, module_path, alias, caps, node_index,
  emit_texts)`：与场景车道同一形状门/字段门/重复门/绑定检查与
  fail-closed 边界（body_foreign/宿主通道调用具名拒）。脱糖产物：
  - 每字段一个 `store` cell（`__age_ev_g_<field>`）；
  - `__age_ev_init()`：写声明初值（会话开启每代一次）；
  - `__age_ev_seed(<字段形参…>)`：props 种子全量覆盖；
  - 每 handler `__age_ev_on_<msg>(<载荷形参…>)`：开头 cell 载入局部 →
    `hook_stmts_lower` 同一脱糖跑业务语句 → **末尾统一提交全部 cell**
    （业务中途 trap ⇒ 零提交，旧态保留——编译期事务性）；
  - 每文本叶 `__age_ev_text_<ti>()`（`emit_texts`）：纯读 cell。
- str 载荷/种子按**借用 `str` 形参 + 一次 `.clone()` owned 局部**铸造
  （执行器入口准入只收 `StrView`，owned `Str` 非法入口实参）。
- `emit_texts=false`（states-only）：f-string 叶在 av.owned/1 不可 lowering
  的既有边界内状态面照常（会话层带文本→states-only 重试并把原因留痕，
  `texts_available=false`）。
  **PLAN-1139 复核**：av.owned/1 现在能 lowering 插值叶（`TextDisplay` +
  `TextConcat`，PLAN-964/975 面），所以 f-string 文本叶在本面**可用**——
  `compile` 一次成功（`compile_count=1`）、`texts_available=true`、
  `read_texts()` 返回按当前状态渲染的 text（`n 1`），且文本求值仍只读
  cell、不计业务入口（`text_evals` 增长，`handler_entries` 不变）。上述
  states-only 重试与 `texts_available=false` 只作为将来 lowering 退化时的
  兜底保留。验证：`component_event_sessions_1106::v02b_text_leaves_are_pure_reads`。

### 会话运行时（`ace-av` `component_event_sessions`）

- `ComponentEventSessionProgram::compile`（一次；`compile_count` 留痕）→
  `open_session(&seeds)`（link + init 恰一次 + 可选 seed 覆盖；每会话独立
  cell 状态根与代次）。
- `dispatch[_seq]`：声明存在性/载荷 arity/类型在效果前验证（错误码保持
  旧场景道合同：`source.age.component-event` / `source.type-mismatch`）；
  成功 = 恰一次 `execute_program_entry_args` 真实派发（av-core def-id 定向
  入口，init 链每代一次；未链函数具名 Infra 拒）。
- 事务：编译期统一提交 + 会话层派发前 cell 备份/失败
  `restore_global_cells`（预算边界残余半提交兜底）；失败不发布半状态，
  失败后合法事件直接处理（不回放恢复）。
- 序号：宿主生成单调 sequence；`dispatch_seq(Some(seq))` ≤ 水位 = 已成功
  事件重投——不重复执行（返回 `Duplicate` + 上次已提交状态）；新序号正常
  执行；同名合法新事件各有各的序号不去重（有界水位，不累积业务历史）。
- 读取：`read_states`（cell 直读零派发）/`read_state`/`read_texts`（每叶
  一次纯读派发，不执行业务 handler）/`last_committed_states`。
- 关闭：`close()`/Drop 标记 released 并释放状态根；关闭后事件/读取具名拒。

### 观察口（执行层 oracle）

`SessionAudit`：`handler_entries`（只在真实执行器派发成功后增长）、
`entry_seqs`（执行器进程序号——真实派发证据，非 wrapper 自增）、
`init_runs`、`links`、`rejected`、`duplicate_ignored`、`released`。
UI 桥级 `EngineExecutionAudit` 汇总（含跨 unmount 的 retired 折入——增量
不变量 `events_delivered == handler_entries` 在生产道全程可对账）。

## 消费合同（auto-ui 桥）

`AceStateEngine` 内部持一次编译的程序；mount=open_session、dispatch=恰
一次 handler 派发、读取/切换零派发、unmount=close 释放；spawn_async/
await_async 沿 968 scheduler 与世代纪律。负控旋钮（`debug_force_replay_lane`
[带状态基线]/`debug_force_rebuild_lane`/`debug_force_getter_dispatch_lane`）
为测试专用真实 producer 注入道，生产路径恒关；旧场景观察链
（`observe_component_scenario_states`）保留为显式离线 oracle，在线无
fallback。

## 边界

- 单 node 源（多单元/跨引用 = IF-981-MODULE；包面 `PackageStateEngine`
  不变，另有 owner）；`MAX_INSTANCES=4`/引擎。
- body_foreign handler（检查函数道承载）与宿主通道调用不进本车道。
- f-string 文本叶 states-only（上文）；外部不可逆 IO 跨进程 exactly-once
  不在域；测试审计效果是非业务观测。
- 已验入口：av `cargo test -p ace-av --test conformance
  component_event_sessions_1106`；UI
  `cargo test -p auto-ui-runtime --features ace-bridge --test
  component_event_sessions_1106`（V-06..08 负控）。

## UI 异步 HTTP（`http.client/1`，PLAN-108 2026-11-22）

组件面 handler 的 VM 原生 `Http.<verb>` 效应族（闭合集：
get/get_json/post/post_json/put/put_json/patch/patch_json/delete；
`get_msg` 不在族——消息桥另案）：

- **源级目录**：`core/src/source/http_ops.rs` 为单一真源
  （callee→符号 `auto.http.<verb>.v1`、参数/结果 VT）；resolve 在
  text-record/collections/AGE* profile 以魔数 receiver 拦截
  （`Http` 被用户局部遮蔽时让位）。`verb`/`arity`/类型不匹配=具名拒绝
  （`source.http-unsupported`/`source.http-argument`）。
- **MIR**：`MirInstr::HttpCall{dst,host,args}`（host=host_imports 索引）；
  ABC `OP_HTTP_CALL 0x58`（Owned 线族恒携 HOST section；split_units 逐
  单元携带并重编号 http host import）。admission 走 host.rs 第三条声明
  类别（category/capability/budget 由 av-core `http_client` 目录核）；
  `http.client/1` 为已知能力，per-run grant `http.client` 在执行侧核。
  console/platform 准入门不覆盖 http 族（缺席在 HttpCall 执行点具名
  fail-closed，无 provider=`Infra "http.client: no http provider…"`）。
- **执行=挂起/续跑**（park/resume，对齐 PLAN-702 段化语义）：
  provider 为 job 式（`http_start→job`/`http_poll→Option`；阻塞请求由
  消费侧线程承担）。HttpCall 首过 start+挂起 `LoopState`（`SuspendedHttp`，
  ip 回退、帧保留）；`execute_program_http_resumable` 续跑。挂起期间同
  会话其它派发照常提交（提交在 handler 体尾）；**统一提交 epilogue 会
  覆盖并发提交**——续跑成功后对源级未赋值字段（`handler_assigns`）做
  保留-重播种（取值在续跑前，并发者胜出；MIR GlobalSet 扫描不可用——
  epilogue 对每字段都发 GlobalSet）。
- **取消/卸载**：会话关闭时 resume 具名拒写（`late result isolated`），
  挂起态随取随弃，零落账。同 msg 重入由消费侧 pending 门忽略（VM T-04
  语义）。http 车道执行墙放宽 300s（默认 wall 装不下 65s+ 慢端点见证）。
- 已验入口：av `cargo test -p ace-av --test conformance plan108_http_component`
  （7 例：准入/fail-closed/三具名拒/遮蔽/落账-交错-保留/取消隔离）；
  AV 生产宿主 65s 慢端点双窗实窗见证见 PLAN-108 §9（归档）。

## 受检媒体包的 HTTP 与定时器（PLAN-117）

受检 UI `Http.get_json` 成功返回解析后的 JSON 值，文本动词成功返回响应文本。已发起的请求发生传输、协议或非 2xx 响应时，对应语言错误可由外层 `catch` 捕获。缺 provider、宿主拒绝、取消和 JSON 解码失败沿各自的失败路径传播。已标记元素视图能力的 Collections 模块携带受检宿主段。普通 Collections 采用既有线格式。受检包的定时器按活动 widget 实例调度。

## 可挂起事件与终态（PLAN-1134）

> 来源：PLAN-1134（2026-11-27 交付；工作树 auto-lang `plan-1134-dev` / auto-ui `plan-1134-dev`，复审见计划 §9）。只写已验行为与具名边界。

### 可挂起事件与终态（PLAN-1134 已验）

- **写法不变**：`on event -> { … }` 仍是唯一事件面；等待用后缀 `.await`，`~T`/`Future<T>`
  只作**结果文档类型**（函数体 `return` 仍是 payload；未 `.await` 就当 `T` 用具名
  `source.type-mismatch`；非 `~T` 值 `.await` 记 `source.age.await`；前缀 `await` 不在作者面）。
- **单步挂起**：handler 在 Http 上挂起时帧交还宿主（哨兵 `PARKED`），
  `take_parked`/`resume_parked_event` 登记并每拍推进一段；续跑重走该事件原本的派发入口
  （根或子实例）。
- **终态集**（每事件恰一次，记在实例的事件台账，序号单调）：`Ok`、`InFlight`、
  `Error(String)`、`Timeout(String)`、`Conflict(Vec<字段名>)`、`Stale(Vec<字段名>)`、
  `Dropped(原因)`（`HttpBusy`/`Superseded`/`Overloaded`/`InstanceReleased`）、
  `Cancelled`、`Closed`、`Overloaded`。台账有界 256 行（丢最旧），可按序号查。
- **字段级提交**：挂起时快照本事件已赋值字段与"读到且不写"的字段；续跑前再取。
  写了且值变了 ⇒ 并发者胜出、本事件对这些字段零提交并报 `Conflict`；
  只读的字段变了 ⇒ `Stale`，该事件零发布、当前状态原样交回，并由桥按最新意图重发一次。
- **按键**：读（handler 无源级赋值）按请求键合并——同键在途时新读取代旧者，旧者
  `Dropped(Superseded)` 零发布；写（有源级赋值）同键在途仍是 `HttpBusy` 拒绝，绝不叠写。
  判据是 `handler_assigns(msg)`。
- **有界队列与过载**：组件车道每实例在途 Http 事件上限 `EVENT_INFLIGHT_CAP = 8`，
  满了新事件立即 `Dropped(Overloaded)`（UI 入队不阻塞）。
- **切片让出**：`set_slice_steps(Some(n))` 后长 handler 每执行段有步数预算，用尽即
  `DispatchState::Sliced`（帧/值/arena 保留，**让出点零提交**），宿主每拍续一段。
- **完成唤醒**：在途请求落地（成功/失败/拒绝都算）时 provider 调
  `notify_backend_completion()`；桌面宿主的 iced 订阅把它变成一次 `BackendWake` → 立刻走
  一拍（结算 + 重绘），不依赖计时器周期。`backend_wake_count()` 供证据面读取。
- **超时**：`checked_http_timeout()`（默认 30 s；验收 seam `AUTO_UI_CHECKED_TIMEOUT_MS`）；
  超时按传输终态结算为 `Timeout`，零发布。
- **包车道（AGE 包面，025 的实际路径）**：`uses_http` 的包每个实例有 owner 线程——
  在途期间后到事件入队（上限 `OWNER_QUEUE_CAP = 16`，超出 `Overloaded`；**不按消息合并**，
  同消息两次点击是两个意图），由 owner 在挂起事件的段之间执行并立即建帧；执行顺序 =
  派发顺序；段间让出实例锁；续跑只提交本事件的字段增量（冲突判据是"续跑后的值 ≠ 挂起前的值"）。


**具名边界（本规格不承诺）**：
1. 包车道**无 `stale` 重发**、同值写入不报 `Conflict`（按零变更处理）——记 D-1134-06。
2. 服务拒绝在受检包车道上**以宿主级错误中止事件**（`http.client: response status N`），
   不经 `catch`；这与现行钉点 `plan981_age_package_av` 一致——记 D-1134-08。
3. §5 的"宿主以一次短派发把 `{请求键, 终态}` 交给同一实例"**未实现**，终态经台账与
   `take_conflict()`/`take_stale()` 交给桥/调用方——记 D-1134-10。

### float 形状的现行归属（分面，2026-11-27 实测）

- **store model 的 `[]float` / `[]f32` 字段**：**可通过**（T-01 的旧归因不成立——旧探针
  生成器丢换行把多行 arm 压成一行，产生了伪门）。
- **`List<float>` / `List<f32>`**：产品预处理（`normalize_store_model`）产出的真实形状，
  `type-arg` 已接受（SD-04）。
- **`api.at` 后端 JSON 的 float 字段与 `[]float`**：`ace_back_api::JsonType` 有 float 臂；
  记录 float 字段与标量/记录列表不再整端点拒绝。
- **剩余缺席按 A2Vue 分母逐项归属**：lane 派生对 store 委托的 handler 缺席、legacy 生成道的
  后端 E0432、受检视图元素表不含 `badge`——都记在 D-1134-02（owner：AutoUI 生成/运行时侧），
  不是 float 形状本身的问题。
