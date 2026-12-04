# auto-ac 原生实例状态（`ac.state/1` 状态根车道）

> Status: active（2026-11-30 PLAN-1165 交付，Design 65；2026-12-01 PLAN-1172 增补 §9 宿主区、挂起与重放）。一份 AC 机器模块在**同一进程内**服务
> 多个实例：每实例一块宿主分配、模块布局的**状态根**；`model` 字段（标量、`str`、已声明 record）
> 在根内按实例持久化，可读、可写、可覆盖、可释放；失败调用返回具名状态、根停在上一次提交，
> 不结束宿主进程。本文只记录已实现且有探针/宿主套件绑定的契约；§8 列明未交项。

## 1. 产物与模式

| 项 | 契约 |
|---|---|
| 构建入口 | `ace_native::acmod::build_root(src, path, alias, capabilities, out_dir, libs)`（宿主 `acmod::build` 是模块模式，未变） |
| 回执 | `ac.mod/1` 不变，新增 `module.state_mode: "root"` 与 `state {abi, size, align, size_entry, open_entry, release_entry}`；`cells[]` 用 `field_entry`＋`width`（4/8 标量、16 `str` 对、其它 4 的倍数为 record 字节镜像） |
| 装载 | `acmod_load::parse_receipt` 接受 `module`/`root`；根模式要求 `state` 块、入口 `params[0] == "i64"`、`state` 三项导出都在导出名录内 |
| 链接 | 根车道**恒链接文本运行时**（入口包装的 epoch API 与 release 的 `ac_rt_own_free` 在其中） |
| 导入审计 | 根模式回执 `verify` 拒 `ExitProcess`/`mn_exit`/`mn_coll_abort`（`acmod.module.forbidden-import`）；模块模式保留既有进程退出契约 |

## 2. 根布局（模块所有，宿主只拿 size/align）

```text
+0        epoch 头（64B：magic / 队列长度·容量·偏移 / desc 偏移·长度 / cells 大小·偏移）
+cells_off cell 表：标量 8B 槽、str 16B 对（ptr i64, len i32）、record = record_layout 字节像（str 叶 12B、align 8）、
          List 16B（集合运行时 `Cell { bits, owned }` 像；根持一个引用，释放走 epoch 延迟队列）
+snap_off 快照（cells_size）
+queue_off 延迟释放队列（queue_cap × 16B）
+desc_off 根内 owned 叶偏移表（每个 str cell 一项＋每个 record cell 的每个 str 叶一项；`open` 写、`rollback` 的 keep-set 读，条目数与 `size` 同源）
```

`queue_cap` 取全模块 `GlobalSet`/`GlobalTake` 站点数＋owned 槽位数的最坏单调用上界（下限 16）。
布局不进回执，模块可改布局而不改 ABI。

## 3. 导出与帧

| 导出 | 帧 | 说明 |
|---|---|---|
| `acmod.state.size.v1` | `() -> i32` | 根字节数 |
| `acmod.state.open.v1` | `(state) -> i32` | 清 cell/队列、写头；`init` 包装先调它 |
| `acmod.state.release.v1` | `(state) -> i32` | 释放根内全部 owned 叶（str cell＋record 的 str 叶）、清零；幂等 |
| `acmod.call.<n>.v1` | `(state, 载荷…) -> i32` | 宿主可见入口：`begin → 体 → commit`；负 status 或 commit 中毒则 `rollback` 并返回该 status（中毒 = `-31`） |
| `acmod.text.<n>.v1`（thunk） | `(state, out, cap) -> i32` | `>= 0` 长度、`-len` 容量不足、`i32::MIN + code` guest 失败；叶内的 guard/status 以**绝对值**折进 `code`（负长度通道承载状态字） |
| `acmod.field.<n>.v1` | `(state, out, cap, status) -> i32` | 标量写 4/8 字节（cap 不足 → `status = -30`）；`str` 写 len 字节（cap 不足 → 返回 `-len`、status 0）；record 写字节镜像（cap 不足 → `-size`）；**List 写元素个数**（`i32`） |
| `acmod.list.<n>.elem.v1` | `(state, index, out, cap, status) -> i32` | 逐元素读回（PLAN-1167）：标量 4/8 字节、`str` 拷文本节点字节（cap 不足 → `-len`）、record 写打包答案（§3a）；越界/不可读元素具名 status，`index` 不越界读 |

## 3a. List 状态载体与元素读回（PLAN-1167）

回执 `cells[]` 对列表 cell 增 `"elements": {kind, type, width, record_size, offsets, fields[]}`
与 `element_entry`；`ac.state/1` 加法兼容不升版，缺 `elements` 的列表 cell 由宿主具名拒。
元素类：`scalar`（4/8B）、`str`、`record`（`fields[]` = name/kind/type/width/offset，声明序）、
`dyn`/`object`（PLAN-1175 已交：经 `mn_json_stringify_cell` 按既有短缓冲 `-len` 协议序列化为 UTF-8 JSON，宿主 `AcGuestEngine` 按 JSON 叶型解码为 `AceStateValue::{Int,F64,Bool,Str,List,Record}`；坏描述符或不可序列化节点经负 status 具名拒绝；不改变既有 `scalar`/`str`/`record` 回执格式）。

**Dyn 文本叶显示（PLAN-1175，D-1097-25）**：stateful 车道的 `MirInstr::TextDisplay` 对 `MirType::Dyn` 输入调用 `mn_json_display`，按装箱值的真实叶型渲染无引号文本（`Str` 原样字节、`Int` 十进制、`Bool` `true`/`false`、`F32`/`F64` 数值格式，与 AV `av-core` 语义一致）；对不可显示的 `Null`/`List`/`Object`/`Record` 或坏描述符返回负状态并经 reason 34（`-1034`）回滚，绝不以整数默认值掩盖叶型。
状态根裸 `List` 若无具体 push 推导且全部赋值为动态来源（如 `json.parse` / `Http.get_json`），由 `age_component::infer_bare_list_fields` 保留为 `List<Dyn>` 状态 cell。
回归绑定：`ace-native::acmod_state_lane::a_dyn_list_cell_and_dyn_text_display_read_back_on_the_stateful_lane`、`auto-ui-runtime::ace_node_desktop_ac::ac_node_desktop_reads_dyn_list_elements_and_text_display_with_two_instances`。

record 元素的答案是 `record_size` 字节镜像（标量按 MIR 偏移）后接每个 `str` 叶的
`(u32 LE 字节长, UTF-8 字节)`，`needed = record_size + Σ(4+len)`，`cap=0` 探测得 `-needed`。
元素帧按**模块 global 序号**命名（与 `cells[]` 字段序号不同；D-1167-03）。

`ListFieldView`（`rows[i].field`）落为**零拷贝借用**：`mn_coll_list_peek` + 逐段
`mn_coll_field_get` + `mn_coll_str_view` 给 `(data, len)`；节点仍由元素/列表持有。

## 4. 内部机器 ABI

- 每个状态化函数的机器帧前导 `state: i64`；**status 首位返回**（`0` 成功、负为具名失败），
  MIR 签名不变。
- 文本叶例外：其帧保持 `(state) -> (ptr, len)`（x64 fastcall 三寄存器返回不可用），失败走既有
  负长度通道，thunk 折进 `i32::MIN + code`。
- 守卫失败返回 `-1000 - reason`；`LangFail` 返回 `-2000`；两者返回前都跑 exit sweep。状态化
  车道不再引用 `ExitProcess`。

## 5. owned 值语义

| 动作 | 语义 |
|---|---|
| 读 `str`（`StrView` 目的） | 借视图（ptr,len），不复制、不释放 |
| 读 `str`（`Str` 目的） | 克隆一份 owned 值（其自身 drop 释放） |
| 写 | 先克隆新值，再替换；旧值恰释放一次（epoch 内入队，提交时释放） |
| 移出 | 取走 (ptr,len)、cell 置空；失败回滚时该值随 epoch 扫掉（不在恢复后的 cell 引用集中），恰一次 |
| record 读/写/移出 | 字节拷贝＋逐 str 叶克隆/释放；`RecordView` 为别名、`Record` 为克隆 |
| 释放 | 根内所有 owned 叶逐次释放；二次 `release` 走空指针，幂等 |

## 6. 调用事务（入口级）

入口包装：`begin`（拷快照、记 ledger 起点、清队列）→ 体 → 成功 `commit`（释放队列）/ 失败
`rollback`（恢复快照，按 ledger 释放本 epoch 内未被恢复 cell 引用的全部分配）。队列满 = 具名
失败 `-31` 并回滚，绝不立即释放（否则破坏回滚保证）。嵌套调用共享入口事务。

### 6a. 隐藏 cell 的快照与回滚（PLAN-1178，D-1097-20）

- **回滚不区分字段种类**：`ac_rt_epoch_rollback` 把整个 cell 表从快照**按字节恢复**（一次 `memcpy`），随后按 ledger 释放本 epoch 内、恢复后不再被任何 cell 引用的分配。恢复不解读 cell 内容，所以标量、`str`、record、`List` 与隐藏 cell（`__age_p_hidden_outbound`／`_navigation`／`_focus`，均为 `List<Str>` 的每派发队列）走同一条路径，不需要也不存在"按种类的克隆"。
- **owned 叶表只是保留集**：`open` 写入根头的叶偏移表（每个 `str` cell 一项、每个 record cell 的每个 `str` 叶一项）在回滚里只用于 `cell_still_owns` 的**指针相等**判定，不触发任何文本克隆。因此隐藏 cell 的 16 字节 `Cell` 映像不会被当作 `(ptr, len)` 读，也就没有"长度为负哨兵 → `ac_rt_own_clone` 失败（`RT-FAIL -2`）"的路径。PLAN-1172 之前回滚逐叶克隆，那是 D-1097-20 的成因；1172 改为字节恢复后该机制已不存在。
- **隐藏队列是每派发的**：入口每次尝试都从快照恢复，所以失败或挂起的派发在队列上压入的行（消息名、各载荷）随回滚消失；成功提交后宿主读到的恰是本次派发的行，不累积此前派发的内容。
- **挂起与失败同律**：可挂起入口在等待期间按失败路径回滚（`suspend` → `rollback` ＋ 列表快照恢复），重放提交恰一次；迟到的应答因日志已随派发结束而无处落地。
- **回归绑定**：`ace-native::acmod_state_lane::a_failed_dispatch_restores_text_and_hidden_queue_cells_to_the_snapshot`（`str` 载荷、先写文本再克隆、压队列后越界取列表元素失败；文本、队列长度与队列行均回到快照，同一根再派发成功，另一实例不受影响）；`ace-native::acmod_host_lane::a_suspended_attempt_restores_the_hidden_queue_and_text_then_commits_once`（挂起路径）。判定力：把回滚改成清零 cell 表时两条用例均变红；把隐藏 cell 登记进 owned 叶表（类型误用）时无可观察影响，符合上述第 2 点。`acmod_host_lane` 的用例共用进程级宿主状态，已加串行锁（普通 `cargo test` 单进程下原先会互相踩）。

## 7. 宿主接入（AutoUI）

`AcGuestEngine` 按回执 `state_mode` 分派：根模式 = 一份模块镜像 ＋ 每实例一块状态根；`init`
逐根执行；`read_all` 走 `acmod.field`，文本走 stateful thunk；派发负 status 转
`acmod.call.status` 错误；析构先逐根 `release` 再卸载。单线程串行派发是当前 epoch 全局指针的
前提。

宿主值型：`AceStateValue::{Int,Bool,Str,F32,F64,List,Record}`（`Record` 按回执声明序）；
`List<Record>` 逐元素读回。载荷帧：≤3 字走专用实参形状，更长走**统一字视图**（`u64` 形参，
Win64 整数槽同形，state + 7 字）。`Tick` 由宿主泵派发（`.Tick` + `interval` ⇒ 250ms，
`acmod.call` 带 int 载荷）。文本叶可显示 `int`/`i64`/`u64`/`str`/`bool`（`true`/`false`）。

## 8. 未交项

- 组件前门的**嵌套字段写**（`.rec.field = …`）仍被 AGE 视图投影拒；探针用整 record 赋值覆盖。
- `Article` 形（多 str 叶）与 023 真页需包导入面（D-1097-03）。
- 宿主多线程派发需重新设计 epoch 绑定（当前仅单线程）。
- `GlobalTake` 的端到端负控需包访问器产者。
- 真窗帧渲染证据待交互桌面复跑（本计划在非交互会话只验证装载与 0 错误）。
- `dyn`/`object` 列表元素与嵌套 `List`/变体元素仍无宿主值型（装载期具名拒）。
- **经容器自引用的递归记录**仍无 Dyn 承载（2026-12-01 PLAN-1097 r55 用户裁定扩写本边界）：
  形如 `type TreeNode { … children List<TreeNode> }`——记录**经 `List` 回指自身**。值域有限
  （叶子处是空列表），但 `DynType`（`av-core/src/dynamic.rs:197`）是**有限物化树**，
  `dyn_whitelisted` 的路径环检测（`mir_verify/mod.rs:1638`）拒任何回边，
  对象字面量转记录时 `record_from_object` 的 `DynTake` 必然落在闭包外。
  影响面：treeview / filetree（WAVE2 首错 `mir.dyn.whitelist: DYN_TAKE type operand … outside the
  erasable closure`）。这两页在已签发 `UI-W1-AV` 的 70 Widgets 分母内；本边界是 **AC W2 的合同
  具名排除**（不计 PASS），与 D-1097-14 的 dyn 行列表排除同族。
  根因实测与三条候选路线（A 对象值域改声明型 / B `DynType` 句柄节点 / C 状态根 record-cell 镜像）
  见 [Design 69](../../design/69-age-object-value-domain-and-recursive-records.md)；
  后续如需支持应按 Design 69 另立计划，不在此扩写。
  - **2026-12-04 更新（PLAN-1217，`a68fe28060` + `auto-ui 9b2c1d21f5`）**：Design 69 r2 已在 AV/AC/A2R 三端落地（允许 `Record -> List<Record>` 回边、`256` 类型节点 / `256` 回边 / `MAX_DYN_DEPTH = 256` 预算、`variant` 递归载荷与非 record 环继续具名拒）；`treeview`/`filetree` 原页在 AV/AC/A2R 三端均 `errors=[]` 且状态对账一致；`041-auto-edit` AC 动态值面（`D-1190-03`）同步闭合。
- **AC W2 的其余 20 页按能力面转出**（2026-12-01 PLAN-1097 r58 用户裁定「全部转出、按现状结项」）：
  下列五类在 WAVE2 census（107 输入，合同分母 104）里**未通过且本计划内不可修**，
  自 AC W2 分母转出至各自后续计划，不计 PASS、不充红；每类的首错与根因实测见 PLAN-1097 r53–r57。

  | 能力面 | 页 | 首错（实测） | 去向 |
  |---|---|---|---|
  | `auto.*` 后端会话命名空间（B 层宿主态） | 020/030/032/027/code-editor/041 | `http.client/1 outside the native surface`、`unknown module auto`、`auto.widget.editor.cursor-line.v1` | [1172](../../plans/1172-ac-host-stateful-services.md) |
  | `future` 值（await 桥） | 015/019/022/023 | `expected list/record, found future` | D-1097-11 → [1173](../../plans/1173-ac-w2-page-await-wiring.md) |
  | store 投影的裸 `[]` / `?T` | 017/021/018 | `field st_contacts is []`、`field st_current is ?Article`、`field st_books is []` | D-1097-27 → [1174](../../plans/1174-ac-w2-store-field-projection.md) |
  | `dyn` 元素的状态根值型 / `Dyn` 进文本叶 | 028/031-paint | `state cell ranked has dyn elements`、`native text display requires an integer input` | D-1097-24/25 → [1175](../../plans/1175-ac-w2-dyn-state-and-text-readback.md) |
  | 视图内事件 / view-escape / move-required / `clone` on future | 003/005/026/029/031-image | `widget-view-unsupported`、`source.view-escape`、`source.move-required`、`no builtin method clone on receiver future` | 003/005 → [1176](../../plans/1176-ac-w2-inline-view-events.md)；026/029 → [1177](../../plans/archive/1177-ac-w2-owned-view-elements.md)；031-image → 1173 归因 |

  **计数说明**：025 已移出 104 分母，1172 保留该页的宿主 HTTP 验证。

  **边界语义**：这 20 页在已签发 `UI-W1-AV` 的分母内（W1 走 AV 入口已收），
  但在 **AC 入口**上落在上述能力面外。AC W2 收据的分母据此为
  **104 = 82 通 ＋ 2 合同排除（treeview/filetree，上一条）＋ 20 转出**。
  任一面后续交付时，须按原 W1 行在 AC 入口复验后回补，不自动计 PASS。
- 宿主 `state_mode: module` 路径在本计划后失去自动化覆盖（固定组用例全走根模式）。
- List 写回"释放恰一次"未以运行时计数器直接断言（epoch 队列 + 回滚/重写用例间接覆盖；D-1167-09）。
- 所有权计数（`invalid_frees`/`live_bytes`）只在非门禁探针的 stderr 轨迹里；门禁用例断言值与隔离，
  不直接读运行时摘要（D-1165-03）。
- 单源两实例无法制造"仅一个 init 失败"：缺按实例的故障注入通道，宿主用例只能见证两个实例同时停用
  （D-1165-04）。
- delay-import 表的符号解析无 fixture/负控；解析按 PE32+/8 字节 INT，VA-based 表 fail-closed（D-1165-05）。

## 9. 宿主区、挂起与重放（PLAN-1172，Design 67 §5 B 层）

### 9.1 根内宿主区（模块私有布局，不进回执）

仅含宿主表的模块在描述符表之后追加：`host { table: i64, flags: u32, seq: u32 }`（16B）与列表快照区
（每个列表 cell 24B：`Cell` 像 + 根内偏移）。`open` 把宿主区清零（世代之初恒未绑定）并清空快照槽；
`release` 全部清零。**lowering 取宿主区偏移只经构建上下文**（整模块布局），不得按函数单元布局推导
——单元只含一个函数，其队列容量及其后一切偏移都可能与模块不同。

### 9.2 绑定

`acmod.host.bind.v1 (state, table:i64) -> i32`：核 `abi == 1`、`count == 27`、`call != null`（否则 `-1108`），
每实例一次（再次绑定 `-1112`），把表指针写进根。宿主在调用 `bind` **之前**完成目录核对：
回执每个 `host_services[i]` 必须可提供、签名相等、能力在宿主授予集内（`ac.host.service-missing`／
`ac.host.signature`／`ac.host.unauthorized`），失败即不调任何 handler。未绑定调用 `-1101`。

**2026-12-03（PLAN-1190）**：目录扩到 `ac.host.table/6`（count 48），**只追加**既有前缀：
表 5 之后新增 `auto.widget.process.exit.v1 (i32)->unit`（`Shape::IntUnit`，效应调用）与
`auto.widget.env.get.v1 (str)->str`。`bind` 的 `abi`/`count` 取值改由回执 `host.table_abi`
与目录共同决定（`Profile::table_contract`：表 6 = count 48），宿主侧
`HostRuntime::new_for_table_abi` 以同一 ABI 构造表；资源类构造（asset/graphics）仍按
`bind_before_init`（以目录里是否含 asset/graphics 服务判定，不再看 ABI 名称）。

### 9.3 挂起与重放

**不做帧挂起。** 每次服务调用取本次尝试内递增的 `seq`（入口调用开头清零）并经表发出；表答 `1`
（PENDING）时函数置根标志 `flags.bit1` 并走"挂起出口"——有状态通道的帧复用状态失败块、状态字 `1`，
无状态通道的帧走零值返回块（同一套出口清扫）。调用方在每次调用**可挂起的被调方**之后检查该标志
（挂起能力按调用图闭包计算；闭包同时收录导出符号与链接名 `fn:<name>` 两种形式）。入口包装见体
状态 `1` 即回滚并返回 `1`。宿主保留载荷，结果就绪后**从入口重放**同一派发：重放中 `seq` 命中日志
的调用不再执行，直到跑完提交。⇒ **已发出的**外部副作用恰一次（由日志保证）、状态写入恰一次；未完成的尝试零状态写入、零帧发布。
重放提交时，若日志里存在本次尝试**未重访**的 `seq`（交错派发改变了 handler 的路径，某个已执行的调用被跳过），
提交被拒为 `ac.host.journal-mismatch`，不发布——否则副作用已发生而结果被静默丢弃。重放**合法地**少发
调用时（例如分支依赖重读的 `time.now` 或 storage，见 L2）同样被拒：具名、安全，但不提交。

| 入口状态 | 含义 |
|---|---|
| `0` | 提交 |
| `1` | 挂起：已回滚，宿主须重放 |
| `<0` | 失败：已回滚（既有） |

宿主状态字（负值经状态失败块回滚后原样成为入口状态；`-1100` 段与既有空间不重叠）：
`-1101` unbound、`-1102` unsupported-service、`-1103` denied、`-1104` reentry、`-1105` deadline、
`-1106` cancelled、`-1107` host-failure、`-1108` frame、`-1109` budget、`-1110` journal-mismatch、
`-1111` attempt-limit、`-1112` already-bound。

### 9.4 可挂起入口的事务扩展

对"可达挂起点"的入口，包装把列表与 storage 纳入事务（其余入口行为与成本不变）：

1. **列表快照先于文本 epoch 开启**（`mn_coll_epoch_lists_begin`）：快照克隆的文本因此早于 epoch 的
   start id，回滚清扫不会释放将被写回的东西。克隆失败则整体释放、不开任何东西。快照按**节点**拍而不按
   cell：多个根 cell 指向同一节点时（`.b = .a` 给 `b` 留下借用句柄）共享一份克隆、各持一个真实引用，回滚
   后别名关系保留；借用句柄经"视为拥有"的视图克隆（克隆只读它）。前 64 个列表 cell 参与去重，之后的 cell
   各自克隆。
2. `ac_rt_epoch_begin` → `mn_coll_storage_begin`（仅当模块链接了集合运行时）。
3. 成功：`ac_rt_epoch_commit` → `mn_coll_epoch_lists_commit`（释放快照与退役引用）→
   `mn_coll_storage_commit`（把暂存写入按序落地；失败**直接返回状态**，根已提交，不做任何还原）。
4. 失败／挂起：`ac_rt_epoch_rollback` → `mn_coll_epoch_lists_rollback`（cell 字节已还原，逐 cell 释放
   现持节点、写回快照、释放退役引用；无开启的快照时为空操作）→ `mn_coll_storage_rollback`（只清暂存，
   新值由清扫释放）。
5. `GlobalSet` 列表臂改调 `mn_coll_drop_deferred`（**仅带宿主表的模块**；其余模块保持 `mn_coll_drop`，见
   `lower::list_drop_symbol`）：快照开启时对旧节点 `retain` 后入退役表再清 cell
   （净效果：退役表持一个引用），提交与回滚各释放恰一次；退役表满或 `retain` 失败时
   `ac_rt_epoch_poison()`（提交拒绝、入口回滚），不再静默退化。
6. `storage.set` 在暂存开启时只记 `(key, 本次调用新分配的 value)`（暂存表接管该值），`storage_get` 先查暂存；同一 attempt 内被替换的
   暂存值立即释放（epoch 内走延迟队列）。
7. `ac_rt_epoch_rollback` 补释放"进入 epoch 之前分配、attempt 内被延迟丢弃、且还原后的 cell 不再拥有"
   的缓冲（D-1097-20 的泄漏面）。

### 9.5 具名限制

- L1 重放重算挂起点之前的纯计算；对状态 cell 的读会读到交错派发提交后的新值（AV 保留帧内局部值）。
- L2 `time.now-sec` 不入日志，重放重读。
- L3 重放走到与日志不符的调用（服务或实参不同）→ `ac.host.journal-mismatch`，回滚。
- L7 回滚时集合节点内**本 epoch 分配**的文本先被文本清扫释放，节点随后释放时对同一缓冲再调一次释放
  （`GlobalTake` 之后亦是）：文本运行时对未知指针只计 `invalid_frees` 并忽略，集合运行时对已释放节点
  只计 `invalid`——都无二次释放，但这两个计数因此上升，不能当作泄漏或双重释放的判据。
- L8 两个根 cell 共享同一列表节点时，回滚后两者共享同一份克隆（别名关系保留，各持一个引用）。
- L9 storage 提交失败时根已提交、暂存只落地了一部分；宿主文案需与"回滚"区分（T-06 复核项）。
- L10 单源 `node` 一旦 model 含列表 cell，front door 翻成 `Auto` profile，`storage`/`Http`/`json`
  原语不再被接纳（既有行为，`widget` 节点经包车道不受影响）。
- L11 **即时副作用不在事务内**：文件写入、编辑器变更一旦发生就不会被回滚撤回；一次尝试在即时副作用
  之后失败（具名状态），根状态回滚而该副作用保留。因此超出在途上限的派发在遇到第一个**可挂起或有
  外部副作用**的调用处就让位、不发出它（纯读仍应答）。
- L12 列表快照开关、退役表与 storage 暂存表是**进程级静态**（与 epoch 全局指针同一前提）：派发必须
  单线程串行，宿主 provider 不得在调用中重入模块入口；嵌套开启会得到具名的 `INVALID`。
