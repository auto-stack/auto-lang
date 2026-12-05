# ace-migration: m2-ac-guest-host — Node 桌面桥的 AC 宿主臂

> Status: active（2026-11-29 PLAN-1097 T-02 交付，PLAN-1161 范围；Design 63 阶段 2；
> 2026-12-01 PLAN-1172 增补 §8 宿主服务与异步派发；PLAN-1173 增补 §8.4 页面派生 `.await` 接线与后端会话）。
> 同一份 Node 源在同一个 Iced 窗口里由 **AC 机器码**执行计数类业务：窗口、会话、代际、
> UI 提交与证据记录沿用 980/981 已交的宿主面，AV 臂本身不改。本文只记录已实现并有回归
> 绑定的事实；§7 列明未交项。

## 1. 选择与边界

| 项 | 契约 |
|---|---|
| 选择 | `AUTO_UI_ENGINE=ac`（进程环境）经 `NodeDesktopBridge::load*`；或直接 `NodeDesktopBridge::load_ac(src, path, instances, module_dir)` |
| AV 臂 | 不改：`AUTO_UI_ENGINE` 为其它值时行为与此前逐字节相同 |
| 不降级 | 模块缺失、回执被拒、**模块不是所交源的构建**、入口帧不符、文本叶数与投影不符、模块带 `Tick` handler、视图的文本叶由循环体展开——都是具名装载失败（`ace.desktop.ac-module: …`），**绝不**静默退回 AV 臂 |
| 源绑定 | 乘载时核对回执 `source_sha256` == 所交源的 SHA-256（`SourceBinding::Require`）。仅 `load_ac_unbound_module`（测试专用）解除 |
| 不做 | 窗口/会话/代际逻辑（全在 `ace_node_desktop`）；guest→host 的 ui980 导入侧 FFI（模块只导入 kernel32/bcrypt）；带载荷的 handler；`str`/record 状态 cell |

## 2. 装载

1. 桥仍经既有装载器走一遍：用 AV 前门**解析视图**（文本叶数、按钮、输入框及其消息绑定）。
   这一步是解析，不是业务；其状态与文本随后被机器读回值整体覆盖（§4）。
2. `AcGuestEngine::load_from(module_dir, path, instances)`：
   - `<stem>.acmod.dll` + `<stem>.acmod.json`，经 `ace_native::acmod_load::parse_receipt` 与
     `LoadedModule::load`（指纹、导出集、导入白名单）校验；
   - 帧检查在映射之前：`init` 与每个 handler 必须是"一个 `i32` 结果、至多三个 `i32` 参数"（标量载荷）；状态 cell 只收
     `int`/`i32`/`bool`（宽 4）与 `f64`（宽 8）；文本叶必须带 thunk；
   - 每实例一份模块副本 `<stem>.i<n>.<pid>-<seq>.acmod.dll`（同路径只映射一份模块，
     所以副本路径每次装载唯一）：先以 `.staging` 名写入并装载，映射后才改成终名。暂存副本按
     字节写入而非 `fs::copy`——后者保留源文件的修改时间，会让刚写的副本带着产物对的构建时间。
     清扫按完整终名匹配其它进程的成品副本；暂存副本**按时间**判定：超过一分钟才视为遗留
     （写入到映射通常只有毫秒级；一个在此间停顿超过一分钟的活进程，其暂存副本会被删掉、随后的
     装载具名失败——已接受的残留）。
   - 清扫同源、属于**其它进程**的副本（仍被活进程映射的删不掉，原样保留）；
   - `run_init`：每实例调用一次 `init`。
3. 模块来源：显式 `module_dir` → `AUTO_UI_ACMOD_DIR` → 由源现构建（需
   `ACE_TEXT_RUNTIME_LIB`；产物落 `stable_ui980_root()/acmod`）。

## 3. 派发与读回

| 动作 | 机器侧 |
|---|---|
| 派发 | 按 `msg` 在回执里找 handler → 按回执 `params` 校形（无形参带载荷、形参不符、`Str` 载荷都在机器码之前具名拒）→ 调导出（`() -> i32` 或 ≤3 个 `i32` 字）→ `machine_dispatches += 1` |
| 载荷驱动面 | 标量载荷目前只有**引擎级**驱动（`AcGuestEngine::dispatch` 带实参的用例）；窗口的输入事件一律铸 `Str` 载荷（本臂按设计拒），点击不带载荷，所以仓内还没有从窗口把 `msg Add(int)` 派发出去的产者 |
| 状态 | `read_all`：按回执 `cells[]` 读各实例副本里的 cell |
| 文本 | `read_texts`：按回执顺序调各文本叶的 thunk `(out: i64, cap: i32) -> i32`（先以容量 0 取长度，再取字节）；thunk 拷完即释放 guest 的 `Str`；guest 取不到文本时 thunk 返回 `i32::MIN + code`，宿主具名报错 |
| 拒绝 | 无形参 handler 收载荷、载荷数与形参不符、`Str` 载荷、消息无 handler、身份越界 → `acmod.call.rejected` 具名拒，**不进机器码** |

handler 的 `i32` 返回值目前被宿主忽略（见 §7）。装载器不按 ordinal／arity／类型核对，帧检查
由本引擎在装载期完成。

## 4. 与宿主面的接缝

- `BridgeEngine::Ac(AcGuestEngine)` 是 `BridgeEngine` 的第三臂，只回答 `mount`／`read_all`／
  `dispatch`；其余对 `BridgeEngine` 的 `match` 走既有 `_ =>`／`matches!` 分支。
- `adopt_ac_guest` 在装载后替换引擎，并用机器读回值覆盖 `last_states`／`last_texts`
  （文本叶数与投影不一致即拒）。
- UI 提交仍是 `ace_node_desktop` 的 `ui_apply_text`／`apply_value`／`diff_and_apply`：机器状态
  变了才提交，`applies` 只在真实提交时增长。
- 会话、代际、迟到事件、关闭重开：`HostSession` 簿记原样复用；重开时引擎不重建，机器状态延续。
- `Mapped` 持 `ManuallyDrop<LoadedModule>`，析构时先卸载再删副本文件；为适配桥的全局
  `RwLock` 声明 `Send`/`Sync`（OS 模块句柄进程级共享，桥只在写锁内访问）。

## 5. 证据面

`evidence()` 新增三个顶层键：

| 键 | 含义 |
|---|---|
| `engine` | `ac` / `av` / `package` / `static` |
| `module_sha256` | AC 臂：回执里的模块指纹；其它臂为 `null` |
| `machine_dispatches` | AC 臂：真正到达机器码的 handler 调用数；其它臂为 `null` |

`machine_dispatches` 是把本臂与"宿主偷读 AV"区分开的 oracle：事件数与它必须逐一相等。

## 6. 回归绑定

auto-ui `crates/auto-ui-runtime/tests/ace_node_desktop_ac.rs`（`--features ace-bridge`；需准备的
ui980 provider 与 `ACE_TEXT_RUNTIME_LIB`，用例内不触发二者的编译；12 例合计 1.5s）：

| 用例 | 判据 |
|---|---|
| `ac_node_desktop_counter_runs_in_machine_code` | 轨迹 `0→1→0→0`；两实例 `(2, 1)`；显示模型＝机器状态；`applies` 增长；`machine_dispatches == 6`；初始文本 `Counter` 来自机器 |
| `ac_node_desktop_refuses_before_ui_effects` | 未绑定目标留一行错误且 `applies` 不动；载荷、未知消息、越界身份在引擎层具名拒，`machine_dispatches == 0` |
| `ac_node_desktop_close_reopen_late_events` | 关闭后事件不动机器状态；重开新世代、状态延续、显示重提交；迟到事件只计 `late_dropped` |
| `ac_node_desktop_refuses_a_module_its_receipt_does_not_describe` | 指纹不符与缺失的产物对都是具名拒装 |
| `ac_node_desktop_two_engines_never_share_state` | 同源两个引擎各有映射副本 |
| `ac_node_desktop_state_comes_from_the_machine_module_not_the_av_engine` | 模块由初值 7 的源构建、桥装载初值 0 的源：读回必须是 7（AV 会给 0）——区分"机器值"与"AV 值"的判别性 oracle（经测试专用入口解除源绑定） |
| `ac_node_desktop_runs_a_stateless_component_text_leaf` | 无 `model` 的 Hello／`你好 Auto`：机器码求值文本叶、宿主提交、无状态 cell、`machine_dispatches=0` |
| `ac_node_desktop_scalar_payloads_cross_and_str_payloads_are_refused` | `Add(int)` 载荷跨入、计数前进；无形参收载荷／个数不符／`Str` 载荷均机器码之前具名拒 |
| `ac_node_desktop_permission_revocation_refuses_before_dispatch` | 撤权后事件不交付、`applies` 与机器派发数不动、状态不变；重新准入后恢复 |
| `ac_node_desktop_binds_the_module_to_the_source` | 同一产物对配改过的源：具名拒装 |
| `ac_node_desktop_sweep_leaves_fresh_staging_copies_alone` | 清扫删其它进程的成品副本与陈旧暂存副本，不动新鲜暂存副本 |
| `ac_node_desktop_staging_copies_are_dated_when_written` | 产物对被回拨一年后装载：活引擎的实例副本仍是一分钟内的新文件 |

真窗（V-AC-DESKTOP，2026-11-29 实测）：
`ace_node_desktop_window.exe --source …/ace-node-counter/src/front/app.at --instances 2 --script
"3:click:0:2,5:click:0:2,7:click:1:2" --min-frames 4`，环境 `AUTO_UI_ENGINE=ac`、
`AUTO_UI_ACMOD_DIR=<产物对目录>` → 退出 0；`engine=ac`、`machine_dispatches=3`、
`frames_rendered` 8–9、状态 `[[count 2],[count 1]]`、`applies=7`、`errors=[]`；窗口进程的运行时
轨迹 `LIT id`／`FREE id` 各 10 次（文本读取无泄漏）。
AV 控制面（`p980_node_desktop_*` 五例）在加入第三臂后保持绿。

## 7. 未交与后续

- handler 的 `Str` 载荷（借用 ptr+len 的所有权规则）拒调；标量载荷已接通。`str`/record 状态 cell：
  拒装（待 D-1097-01 的状态车道）。
- 无 `model` 的静态组件（Hello／中文函数）已可运行：文本叶由机器码求值、宿主提交；模块构建走
  `compile_component_event_program_allow_stateless`，AV 的 strict 入口未改。
- handler 的 `i32` 返回值语义未在宿主侧处理。
- 借用/owned 输入、权限撤销两项 OWNER 负控未针对 AC 臂单测（会话与权限面与 AV 臂共用同一段
  宿主代码）。
- "宿主偷读 AV"：装载器仍用 AV 前门解析视图并构造 AV 引擎，其 `mount`／`read_all` 结果在被
   丢弃前已被计算；`last_states`／`last_texts` 由机器值覆盖，叶数、字段名、输入类型等
   **类型信息**仍取自 AV。判别性 oracle 是上表最后一例。
- 四条负控中"拆掉 UI 提交"与"切断派发"由 `applies`／`machine_dispatches`／显示值的联合断言
  判别，没有单独的故障注入用例。
- 视图解析仍借道 AV 前门（`AceStateEngine::new`）；是否改为纯解析入口待定。
- `Tick` 拒装与循环体文本叶拒装两条只有代码路径，没有夹具用例（仓内没有现成的最小源）。
- 进程退出不走析构时，本次的实例副本留到下一次其它进程装载时才被清扫。

## 8. 宿主服务与异步派发（PLAN-1172）

模块经**受控回调表**调用已授权的宿主服务（不让模块导入宿主 DLL；导入白名单不变）。
`AcGuestEngine` 在 `run_init` 之后、首个 handler 之前逐实例绑定；装载 `adopt_engine` 时若线程上
有 `NodeDesktopBridge::stage_ac_host(provider, grants)` 的提供则用它，否则提供默认的
`UiAcHostProvider` 与 `default_grants()`（`http.client/1`、`widget.editor/1`、`widget.host/1`）。
模块需要服务而宿主未提供 → `ac.host.no-provider`，装载在 `init` 处具名失败。**默认授予是一项设计决定
（D5）**：与 AV 臂装载时默认装 HTTP／控件 provider 同一策略；需要收紧时由宿主先 `stage_ac_host` 提供自己的
provider 与授予集。

### 8.1 提供面

| 面 | 契约 |
|---|---|
| `AcHostProvider` | `services()`（当前可提供的目录 id）、`start(instance, service, args)`（即时 `Done`／作业 `Job`）、`poll(job)`、`cancel(job)`、文件授予三方法 |
| HTTP | 经 AV 臂同一 `UiHttpProvider`（每请求一线程；`auto:back:` 作用域 URL 进受检后端）；超过 `AUTO_UI_CHECKED_TIMEOUT_MS`（默认 30s）结算 `-1105 ac.host.deadline`，迟到的应答丢弃 |
| 编辑器 | 经共享 `UiWidgetHostProvider`（生产编辑器注册表）。默认宿主只服务 `cursor-line`、`cursor-col`、`selection-len` 三个读服务；其余编辑器服务与 `fs.tree` **不服务**，在准入处以 `ac.host.service-missing` 拒绝——`services()` 只列真正服务的，不会在 handler 里才失败 |
| 文件 | 每实例一份 `FileSession`：无授予不可读；模块给的相对路径按授权根补全后经受检 `with_open_target`；`write-text` **创建或替换都需要 `create` 授权**（新建文件是会话的 `CreateFile`，已有文件经授权目标写入）；越界、无权一律 `-1103 ac.host.denied`。桥：`grant_ac_file_read`／`grant_ac_file_writes`／`revoke_ac_file` |

### 8.2 派发生命周期

- **日志按派发分册**（每实例独立）：命中时校验 `(service, 实参哈希)`，不符 `-1110`；提交时若日志里有
  本次尝试未重访的调用，同样拒为 `ac.host.journal-mismatch`（不发布）。provider 对每次调用恰被问一次；重放读日志。上限：日志 4096 条、每尝试 64 次重放（`ac.host.attempt-limit`）、
  文本 1 MiB。
- 入口答 `1` → `DispatchOutcome::InFlight`（本拍不发布）；桥的 `step_ac_host`（`step_inner` 内，
  与 `step_component_ticks` 相邻）每拍结算作业并重放，提交后与直接派发同样 `refresh_texts`、
  `dispatch_log`、`diff_and_apply`；失败具名入 `errors` 并留一条空快照记录（同 AV 的丢弃完成记录）。
- **与 AV 一致**：挂起期间同实例其它派发照常提交；每实例 1 个在途挂起派发，第二个在其下一个
  **可挂起或有外部副作用**（目录 `effect`）的调用处让位——`Dropped(HttpBusy)`，静默，且不向 provider
  发出该调用（纯读仍应答）。即时副作用不在事务内（见 `native-instance-state` §9.5 L11）。
- 取消的 job 线程无法中止：其应答在结束后被丢弃，槽位由下一次泵回收（`settle` 先调 provider 的 `reap`）。
- AC 臂的文件服务比 AV 臂的 `File.*` 内建更严：后者没有任何授权。
- 撤权 `revoke_ac_host(instance?)`：在途派发丢弃、job 取消，后续调用 `-1103`，直至 `grant_ac_host`。
- 关窗 `close_lane`：取消全部在途；旧会话的迟到应答无日志可落，不写状态不发布。引擎释放同理。
- AC 臂合成 Tick 的载荷按 handler 帧决定（不收载荷的 Tick handler 此前每拍被拒）。

### 8.3 证据面

`AcGuestEngine::host_in_flight(identity)`、`host_provider_calls()`、`host_services()`、`needs_host()`。
回归绑定：`ace_node_desktop_ac_host`（绑定校验、在途/重放、busy、两实例、释放、撤权、编辑器真实游标、
文件授权）、`ace_node_desktop_ac_http`（原异步探针页 `032` 经真实桥与本机 HTTP：挂起期间可交互、
恰一次提交、受检超时、关窗迟到）；auto-lang `acmod_host_lane`（绑定、即时、挂起重放、事务回滚、
`Init` 消息、显式 `await` 与文本 helper 的两级传播、无服务模块不变）。
全量普查（装载+init）：84 → 86/107，新增 `widgets/code-editor`、`ui/032-handler-async-probe`，零回退。

### 8.4 受检页面派生 `.await` 接线与 `back.api` 复用边界（PLAN-1173）

- **显式 `.await` 跨包派生**：`ace_back_api` 为所有 `use back.api` 端点生成单层延迟返回 `~T`（`VT::Deferred`）。在 AGE 包面（`SourceProfile::AgePackage`），handler 内的显式 `.await` 同时支持赋值/值位（`.cards = all_cards().await`、`let s = open_file(...).await`）与裸语句位（`create_card(...).await`）：`cst/project.rs::project_handler_call` 将 `ExprKind::Await(Call { .. })` 投影为 `ComponentStmt::Effect`（不落 `body_foreign`），`age_component.rs` 的表达式遍历统一穿透 `ExprKind::Await`。
- **遗失 `.await` 的前门拒绝**：在 `age_future` 面上，赋值位遗漏 `.await` 报 `source.type-mismatch`（`found future`；如 `031-image` 的 `let session = open_file(...); .session_id = session` 因 `wrap_owned_transfer` 自动包 `.clone()` 报 `no builtin method clone on receiver type future`），裸语句位丢弃未等待的 `~T` 报 `source.age.await`（`resolve.rs` 不再静默丢弃），对非 `~T` 值写 `.await` 报 `source.age.await`。
- **Store 准备与 `Str` 辅助函数错误传播**：AutoUI `ace_source_prep::clone_store_handler_field_reads` 为 `.str` 字段实参补 `.clone()` 时保留 `)` 后的尾缀（如 `.await`）；`ace-native` stateful 车道 `emit_checked_call_inner` 对无前置 `status_channel` 的 `Str`/`StrView` 返回值调用方同样检查 `results[1] < 0`，确保 `~Str` 辅助函数的宿主/trap 负状态传播并回滚，不再静默吞错。
- **AC 进程内受检后端**：`NodeDesktopBridge::load_front_package` 在 merged 拓扑下同时支持 `BridgeEngine::Ac`，经 `AcGuestEngine::set_app_backend` → `UiAcHostProvider::set_app_backend` 将进程内 `FileBackendSession` 挂到共享 `UiHttpProvider`，复用 1172 的日志、挂起/重放、超时与关窗取消契约。
- **回归绑定**：`ace-core::plan1173_page_await_wiring`（5 例）、`ace-native::acmod_host_lane::a_package_derived_page_suspends_on_explicit_await_and_bare_await_stmt`、`auto-ui-runtime::ace_source_prep::plan1173_clone_store_field_reads_preserves_trailing_await`、`auto-ui-runtime::ace_node_desktop_ac_http::a_back_api_package_page_awaits_through_the_ac_host_and_drops_late_replies_after_close`。原页 `031-image-viewer` 在 AC 入口 `exit=0`（`engine=ac`、`errors=[]`）；`015`/`019`/`022`/`023` 均越过 `found future` 首错，后续卡点为非 await 面（`D-1173-02`～`04`）。

### 8.5 W2 剩余原页边界与验收（PLAN-1225）

- **多段 `.await` 与 `auto_val::Node` JSON 序列化（`015-notes` / `D-1173-01`）**：
  - `auto-lang-core/src/vm/ffi/http_server/value_json.rs::heap_object_to_json` 补齐 `auto_val::Node`（`CREATE_NODE` 结构体/类型字面量）分支，按 `node.props_iter()` 递归序列化为 JSON 对象（消除 `GET /api/notes` 返回 `[null, ...]` 导致的 `-1019 DYN_TYPE` 与 `POST /api/notes` 返回 HTTP 500 导致的 `-1103 ac.host.denied`）。
  - `auto-ui-runtime/src/ui/ace_back_api.rs::JsonDecoder::decode` 移除 `JsonType::List(inner)` 上对 `Int | Bool | Text` 的排除守卫，使 `[]str`（如 `Note.tags`）逐元素解码；`ace_source_prep.rs::copy_reused_list_stores` 与 `rewrite_compound_blocks` 在重写块时保留首尾换行（确保 `tag_input.at` 解析）；`back_proxy/native_files.rs` 在非 2xx 应答错误中保留 UTF-8 body 诊断。
- **Epoch 内临时字符串即时释放与跨 epoch 延后释放（`028-launcher` / `D-1097-17`）**：
  - `text-runtime/src/epoch.rs` 新增 `is_epoch_local(ptr)`（`e.id > EPOCH_START_ID`）：在活动 epoch 内分配的临时字符串不可能存在于 pre-epoch 快照中，`owned_free` 直接走 `release_locked` 即时释放，不再占满 `H_QCAP` 延后释放队列；pre-epoch 分配仍走 `defer_free`，超限依然返回 `-31 ERR_QUEUE_FULL` 并完整回滚。
- **`try { ... } catch { ... }` 内 self-handler 跨 unwind 状态快照（`029-photo-gallery` / `D-1177-01`）**：
  - `ace-core/src/source/age_package/widget_runtime.rs::expand_store_call_markers` 在 `Stmt::Try` 主体传 `preserve_on_unwind = true`，在 `CtorNamed` 打包前用 `Stmt::Let` 快照组件状态槽与出站队列；`resolve.rs::is_age_state_slot` 覆盖 `age_component::outbound::{FIELD, FOCUS_FIELD, NAVIGATION_FIELD}`，由既有克隆规则在只读处克隆拥有槽位、拷贝标量，避免异常 unwind 边触发 `mir.use-after-move`；用户局部变量不快照，仍受 `source.move-required` / `mir.use-after-move` 严格拒绝。
- **原页与回归绑定**：四页原工程真窗（`AUTO_UI_ENGINE=ac`）全部 `exit 0`、`errors=[]`、`frames_rendered>=43`（`015-notes` 6→7 笔记、`028-launcher` 12 启动项、`029-photo-gallery` 7 张真实 PNG、`widgets/code-editor` 去重 `.CursorMoved` 后游标/编辑脚本通过）。回归：`auto-lang-core::value_json`、`ace-core::plan1216_wave4c`、`ace-native::acmod_package_lane`（16/16）、`ace-native::acmod_json_lane`（12/12）、`auto-ui-runtime::ace_node_desktop_ac_host`（12/12）、`ace_node_desktop_ac_http`（多 `.await` + `015-notes` 往返）。

