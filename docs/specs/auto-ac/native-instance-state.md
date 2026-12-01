# auto-ac 原生实例状态（`ac.state/1` 状态根车道）

> Status: active（2026-11-30 PLAN-1165 交付，Design 65）。一份 AC 机器模块在**同一进程内**服务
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
`dyn`/`object`（宿主值型未交 → 装载期具名拒）。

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
- **AC W2 的其余 20 页按能力面转出**（2026-12-01 PLAN-1097 r58 用户裁定「全部转出、按现状结项」）：
  下列五类在 WAVE2 census（107 输入，合同分母 104）里**未通过且本计划内不可修**，
  自 AC W2 分母转出至各自后续计划，不计 PASS、不充红；每类的首错与根因实测见 PLAN-1097 r53–r57。

  | 能力面 | 页 | 首错（实测） | 去向 |
  |---|---|---|---|
  | `auto.*` 后端会话命名空间（B 层宿主态） | 020/030/025/032/027/code-editor/041 | `http.client/1 outside the native surface`、`unknown module auto`、`auto.widget.editor.cursor-line.v1` | PLAN-1172（已立项） |
  | `future` 值（await 桥） | 015/019/022/023 | `expected list/record, found future` | D-1097-11，需新计划 |
  | store 投影的裸 `[]` / `?T` | 017/021/018 | `field st_contacts is []`、`field st_current is ?Article`、`field st_books is []` | D-1097-27，需新计划 |
  | `dyn` 元素的状态根值型 / `Dyn` 进文本叶 | 028/031-paint | `state cell ranked has dyn elements`、`native text display requires an integer input` | D-1097-24/25，需新计划 |
  | 视图内事件 / view-escape / move-required / `clone` on future | 003/005/026/029/031-image | `widget-view-unsupported`、`source.view-escape`、`source.move-required`、`no builtin method clone on receiver future` | 组件前门，需新计划 |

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