# 67. AC-HOST 服务面：模块内值服务与宿主态服务（`ac.state/1` 的 host 服务层）

> Status: draft（2026-12-01，L2 设计；承接 PLAN-1097 T-03b 实测与 D-1097-13：025/028/031 三页的
> 首错都停在 `mn.unsupported.widget-host: auto.json.* needs the hosted widget-host service (AC-HOST)`）。
> 本设计冻结"状态根车道的宿主服务分两层、各自怎么落地"；实施按 §6 拆分。
> **r2（2026-12-01）**：按用户评审 r1 的两条必改修订（`core` 浮点优先、`stringify` 容量契约），用户裁定
> 保留浮点支持并立即在 PLAN-1097 T-03c 实施 A 层。**A 层已实施**（`acmod_json_lane` 10/10，与 AV 逐字节
> 对照；实施回填见 §4.6）。B 层未开工，另立计划、独立评审。

## 1. 问题与实测

- **现状**：状态化 lowering（`LowerMode::Stateful`）对 `PlatformCall` 只服务五个族——`storage.get/set`、
  `time.now-sec`（`lower.rs` 的 Stateful 分支），其余（含全部 `auto.json.*`、`back.api` 的 Http、
  `auto.widget.editor.*`、router/file）一律具名拒 `mn.unsupported.widget-host … (AC-HOST)`。
- **页面实测（WAVE2 p24，84/107；源码级盘点 2026-12-01）**：

  | 页 | 首错 | 该页用到的宿主面（源码计数） | 归层 |
  |---|---|---|---|
  | 028-launcher | `auto.json.stringify.v1`（`command_palette.palette_commands`） | `json.parse`×3、`json.stringify`×1、`json.has_key`×8（包）、`storage.get/set`×16、`ui.focus`×1（已落地） | **A 层** |
  | 025-sys-monitor | `auto.json.stringify.v1`（`api_kill_process`） | `storage.get/set`×13、`back.api`×2（Http 族） | **A 层** ＋ **B 层** |
  | 031-paint | **`PLAN-1167 T-01b2: str/record list elements need the owned-node bridge`**（D-1097-15 缺口 2）；`json.parse` 在页面更后面，p24/p25 普查均未走到 | `storage.get/set`×2、`json.parse`×1 | 缺口 2 在先，A 层不动这一页。**r2 更正**：r1 写"031 首错是 `json.parse`"沿用了 r68 的叙述，与普查数据不符 |
  | widgets/code-editor | `auto.widget.editor.cursor-line.v1` | 部件宿主 action | **B 层** |

- **已落地的前置**：storage 与 clock 已按"模块内服务"交付（r33，`ac_rt_storage_get/set` 在集合运行时内，
  `mn_coll_init_hosted` 在任何 handler 之前装好分配器与预算）；`ui.focus`、路由请求、对外消息已走事件态车道（r66/r69）。
- **AV 侧的既有语义**（`av-core/src/json_value.rs`，本设计的行为基准）：`json.parse(text) -> Dyn`
  （对象→Object，数组→List，整数→I32，否则 F64，`null`→Nil，字符串→detached Str）；`json.stringify(value) -> Str`
  （无空白紧凑格式，Object 按插入序，文本按 JSON 转义，F32/F64 按 `{x}` 最短拼写）；
  `json.has_key(value, key) -> bool`（非 Object 一律 false）；`json.number-f32(value) -> f32`（非数值/非有限具名错）。
  预算：文本 1 MiB、深度 256、节点 65 536、单次调用 64 KiB。**错误一律具名返回，绝不静默接受未知符号。**
- **结构事实**：集合运行时（`collections-runtime`，no_std 静态库）已经依赖文本运行时
  （`ac_rt_own_from_lit/clone/free`），Object/List 节点持有子 `Cell`，`Dyn` 即带描述符的 Cell 节点
  （`mn_coll_dyn_pack`）。即"在运行时内构造一个 JSON 值的 Cell 图"所需的原语都已存在。

## 2. 结论先行

AC-HOST 不是一件事，是**两层**，各有不同的所有者与落地方式：

| 层 | 性质 | 例 | 落地方式 | 所有者 |
|---|---|---|---|---|
| **A. 模块内值服务** | 纯函数：输入是值，输出是值，不读宿主状态 | `json.parse/stringify/has-key/number-f32` | 集合运行时新增 `mn_json_*`，生成代码发一条调用；与 storage 同纪律 | auto-lang（collections-runtime ＋ native lowering） |
| **B. 宿主态服务** | 需要宿主进程的状态或 I/O | `back.api` 的 Http、`editor.cursor-*`、router、file | 模块经**受控回调表**请求宿主执行；需要装载契约与宿主桥两侧的变更 | auto-lang（装载/导入）＋ auto-ui（`AcGuestEngine`/`NodeDesktopBridge`） |

A 层不需要宿主参与，可先做并独立清页（028 整页、031 的 json 段）；B 层改装载契约，单独评审后实施。

## 3. 备选

| 方案 | 内容 | 结论 |
|---|---|---|
| **A1：运行时内实现** | `mn_json_parse/stringify/has_key/number_f32` 进集合运行时，操作 `Cell` | **采纳（A 层）**：与 storage/clock 同一模式；所有权、释放、epoch 延迟释放全部复用既有 Cell 纪律；无新 ABI 契约面 |
| A2：生成代码内联 | lowering 把 parse 展开成一串 `mn_coll_*` 调用 | 否：解析是有循环/分支/递归的算法，内联进每个调用点使代码体积与验证面失控；且预算计数无处安放 |
| A3：宿主回调 | 模块调用宿主，由 auto-ui 的 AV 执行器代算 | 否：纯函数绕一圈宿主，引入 B 层的全部复杂度去换零收益；且破坏"AC 机器码自己执行"的可定位证据 |
| **B1：受控回调表** | 装载时宿主向模块实例注入一张函数指针表（按符号索引），模块 `PlatformCall` 经表调用；调用带预算/截止/重入约束 | **采纳方向（B 层）**，细节单独评审（§5） |
| B2：模块直接导入宿主 DLL | 模块 import 一个宿主提供的 DLL 导出 | 否：违反装载契约——`IMPORT_ALLOWLIST` 只收 `KERNEL32.dll`/`BCRYPT.dll`（`acmod_load.rs`，越界即 `acmod.module.import`），支持库符号另走支持库解析而不是 DLL 导入；每个宿主一个 DLL 也破坏"同一模块副本可装载"的回执绑定 |
| B3：事件车道承载 | 把 Http 等请求作为对外消息发给宿主，结果经下一帧回灌 | 仅适合"发后不等"的形态；`back.api` 的 `let wire = json.parse(Http.get_json(url))` 是同步取值，需要 B1 的同步/回调桥（与 D-1097-11 的 await 桥同族） |

## 4. A 层设计：模块内 JSON 值服务

### 4.1 运行时接口（集合运行时，`extern "system"`，与 `mn_coll_*` 同调用约定）

```text
mn_json_parse(src: *const u8, len: i32, dst: *mut Cell, words: *const JsonWords) -> i32
mn_json_stringify(bits: u64, table: *const u8, table_len: u32,
                   out_ptr: *mut u64, out_len: *mut i32, words: *const JsonWords) -> i32
mn_json_has_key(bits: u64, key: u64) -> i32     // 1 / 0；key 是 Dyn(TEXT) 节点 handle
mn_json_number_f32(bits: u64, out: *mut f32, words: *const JsonWords) -> i32
```

（以上为实施定稿的签名；与 r2 草案的差别及原因见 §4.6。）

- **描述符由 lowering 传入，运行时不自造**（实测约束，2026-12-01）。native 的 Dyn 值是带
  `[u64; 4]` 描述符的 DYNAMIC 节点，描述符是 `collections_layout::descriptors` 按模块类型表算出的
  结构指纹，生成代码以**常量**发射；`mn_coll_dyn_take` / `mn_coll_object_get` 都做描述符**精确匹配**。
  实测 028 的 MIR：读 `record.id` 是 `DynTake{ty: Object(Dyn)}` 再 `ObjectGet{elem: Dyn}`，读叶子是
  `DynTake{ty: Str}`。所以 `mn_json_parse` 收一张 `JsonWords`（`Dyn`、`Object{Dyn}`、`List{Dyn}`、
  `Str`、`I32`、`F64`、`Bool`、`Nil` 各四字），按**值的具体类型**给每个节点打标：顶层对象打
  `Object{Dyn}`，对象条目的 `value_type` 打 `Dyn`，条目值自身是打具体类型的 DYNAMIC 节点，叶子 payload
  是即时 Cell（标量）或 TEXT/LIST/OBJECT 节点。运行时没有任何模块类型信息，也不可能自己重算指纹。
- **`mn_json_parse`**：`dst` 收一个 owned `Dyn` Cell。失败时 `dst` 保持调用前的值，已建的节点图全部释放。
- **`mn_json_stringify`**：`bits` 是 Dyn 的节点 handle；输出是**运行时定长的 owned 文本缓冲**
  （文本运行时分配器，与状态车道的 `str` 对同一所有权），经 `out_ptr/out_len` 交回——见 §4.5 的容量契约。
  `names` 是模块只读数据里的**记录字段名表**（按记录描述符四字索引）：mn 的 RECORD 节点只存 `type_fp`
  与按序的 Cell，**不带字段名**，而 AV 的 stringify 按描述符输出字段名；没有表项的记录具名拒（不猜名）。
- **所有权**：parse 产出的节点归 `dst` 槽所有，随槽的既有路径释放（`mn_coll_drop`/出口清扫/epoch 延迟队列），
  **不新增**释放点；stringify/has_key/number_f32 只读，不改变 `bits` 的引用计数。
- **初始化**：与集合族共用 `mn_coll_init_hosted`——模块 touches 到任一 `mn_json_*` 即
  `needs_collections(module)` 为真（判定表需把 `auto.json.` 加进去，`acmod_state.rs`）。
  链接面不变：新符号在已链接的集合静态库内，模块的 DLL 导入仍只有 kernel32/bcrypt（装载审计不变）。

### 4.2 行为合同（与 AV 逐项对齐，差异必须在此具名）

| 项 | AV（基准） | A 层 | 备注 |
|---|---|---|---|
| 对象 | `Value::Object`（文本键） | Object 节点，**插入序** | stringify 输出序与 AV 一致 |
| 数组 | detached List | List 节点 | |
| 整数 | 能落 i32 则 I32，否则 F64 | 同 | i64 整数走 F64（与 AV 同，保字节一致） |
| `null` | Nil | Nil 描述符 | 复用 r71 的零 Cell 形式 |
| 字符串 | detached Str | 文本运行时 owned 节点（`ac_rt_own_from_lit`） | 须校验 UTF-8；非法即具名错 |
| 转义 | `serde_json::to_writer` | 按同一规则手写：`"` `\` 用短转义，`<0x20` 用 `\b\f\n\r\t` 或 `\u00XX`，其余原样（含非 ASCII） | 见风险 R3 |
| 浮点拼写 | `format!("{x}")`（Rust 最短 round-trip） | **同一个 `core::fmt` 的 `Display`** | 集合运行时是 `no_std`，`core` 本身就有 `f32/f64` 的 `Display`/`FromStr`；`text-runtime` 已用 `core::fmt::Write` 格式化 `f32`（`ac_rt_own_display_f32`）并链接进通过导入审计的模块。**不引入外部实现** |
| 浮点解析 | `text.parse::<f64>()` | **`core::str::FromStr`** | 同上 |
| 深度/节点/文本预算 | 256 / 65 536 / 1 MiB | 同值；超限＝资源错（负状态码） | AV 对 json 的 `max_call_bytes`（64 KiB）只是准入声明，执行点**不**强制——A 层也不设每调用的字节上限 |
| 尾随内容 | 具名错 `trailing content` | 具名拒 | |
| `has_key` 非 Object | false | 0 | |
| 未知符号 | `json.unknown-symbol` | lowering 具名拒（不进运行时） | |

### 4.3 Lowering（`native/src/lower.rs`，Stateful 的 `PlatformCall` 分支）

实测 MIR 形状（028 的 `palette_commands`，`ACE_DUMP_MIR`）：`json.stringify(x)` 是
`DynPack x` → `PlatformCall(dst: Str)`；`json.parse(s)` 是 `View s` → `PlatformCall(dst: Dyn)`；
`json.has_key(v, k)` 是 `DynPack v`、`DynPack k` → `PlatformCall(dst: Bool)`。即**四个符号的实参都已是
Dyn 节点或文本视图**，lowering 不需要再做类型桥：

- `parse`：实参是文本视图 `(ptr, len)`；`dst` 是 `Dyn` 的 Agg 槽。发
  `mn_json_parse(p, l, agg_addr(dst), words)`，`words` 指向模块只读的 `JsonWords` 块（按 `dyn_words` 取，
  缺的类型按同一叶指纹配方补，见下）。负返回走既有状态失败块（回滚靠既有事务）。
- `stringify`：`bits = list_bits(arg)`；发 `mn_json_stringify(bits, names, names_len, &ptr_slot, &len_slot)`，
  成功后 `def_pair(dst, ptr, len)`。失败时 `dst` 不被写入（槽保持入口占位，由出口清扫回收）。
- `has_key`：实参两个 Dyn 节点；键是 TEXT 节点 → 取其 `(data, len)`；返回 `icmp != 0` 归一到 bool 载体。
- `number-f32`：`bits` 取 Dyn 节点，返回写到 F32 载体。
- **`JsonWords`**：`collections_layout` 新增 `json_words(unit)`，八组描述符各取模块类型表里的现成项；
  类型表里没有的（如模块从不出现 F64）按 `descriptors` 的同一叶配方算（`i32`/`bool`/`nil`/
  `dynamic/cell16`/`utf8`，以及 F64 的 `f64` 或 `numeric-immediate`，取决于同一个 `exact_values` 条件）。
  取到现成项时 `debug_assert` 与叶配方相等——两处配方一旦漂移即在测试里暴露。
- **记录字段名表**：每个模块一张只读数据块（与字符串字面量同一 `declare_data` 路径），条目
  `[描述符 4×u64][字段数 u32][名字节数 u32][逐字段 NUL 结尾的 UTF-8 名]`，覆盖该模块类型表里的**全部**
  record 类型（线性扫描，记录很少；不依赖实参的静态类型，列表里的记录元素也能查到）。
- **准入**：`json.value/1` capability 已在 `caps()` 里；装载侧不变。

### 4.4 判别力要求

每个符号至少一条定向用例，且**回退运行时实现时必须红**：

1. **字节对照（硬证据）**：同一输入在 AV（`ace_av_core::json_value::dispatch`，在测试进程里直接调）与 A 层
   （经完整 lowering + 机器码）产出的 `stringify` 字节**逐字节相等**。语料至少覆盖：
   `-0.0`、`f32` 与 `f64` 的精度差（如 `0.1`、`1.5`、`2`）、超出 `i32` 的整数（`2147483648`、`-2147483649`、
   `9007199254740993`）、极端指数（`1e308`、`5e-324`、`1e-400`→`0`）、转义（`"`、`\`、`\n`、`\u0001`、非 ASCII）、
   空对象/空数组/嵌套、记录字段名与顺序。
2. **往返**：`parse` 后 `has_key`、成员读、标量叶子读逐一断言；`stringify(parse(t)) == t'`（AV 同一函数的输出）。
3. **容量（见 §4.5）**：输出**跨过 4 KiB**（约 300 KiB）且跨过 1 MiB 的用例必须成功——否则就是草案里的
   固定缓冲回归；超预算的用例必须以**资源**状态失败，且输出参数不被写入。
4. **负控**：尾随内容、坏转义、深度 257、无字段名表的记录、未知符号各一条具名拒；parse 失败后 `dst` 保持原值，
   失败路径上每个错误分支都释放已 retain 的节点（用例证据：失败派发之后，同一根上的成功派发与 `release` 均返回 0）。
5. **失败无副作用**：handler 因 json 失败而返回负状态时，状态根回滚到上次提交（沿用状态车道的既有事务用例）。
6. 页级：028 与 031 在 WAVE2 oracle 上首错前移（不要求转绿——025 还卡 B 层）。

### 4.5 `stringify` 的容量契约

草案 r1 的 **4 KiB 固定栈缓冲是错的**：AV 的 `stringify` 没有输出上限（只有深度 256 与可用内存），
固定缓冲会让一部分 AV 能序列化的值在 AC 提早失败。r2 改为：

- **输出由运行时定长**：`mn_json_stringify` 先做一遍**只计数的序列化**（同一个序列化函数配一个计数 sink，
   无分配、无临时值），得到总字节数 `n`；再向文本运行时要一块 `n` 字节的 owned 缓冲，做第二遍写入。
   调用方不提供缓冲，所以**不存在"容量不足"这一类调用方可见的状态**——输出永远要么完整，要么没有。
- **三类结果互不混淆**：

  | 结果 | 返回 | `out_ptr` / `out_len` | 语义 |
  |---|---|---|---|
  | 写入成功 | `0` | 非空指针 / `n ≥ 0` | 缓冲归调用方槽所有，走 `str` 的既有释放 |
  | 预算不足 | `RESOURCE (-22)` | **不写** | 计数超过预算，或分配被既有资源预算拒绝（`precheck`/文本运行时预算） |
  | 其他错误 | `INVALID (-23)`、`DYN_TYPE (-30)`、`CANCELLED (-26)`、`INJECTED (-25)` | **不写** | 非值节点、无字段名表的记录、深度超限、取消、注入 |

  状态码与集合运行时既有的一族（`mn.collections.runtime/4`）同一取值空间，生成代码用既有的负状态守卫分流。
- **预算取既有资源预算，不另设更小的数**：节点与缓冲经 `new_node(TEXT, 0, guest)` 的 `precheck`
  （hosted 实例的 guest/managed 上限）；深度上限 256 与 AV 同。即"受现有资源预算约束的输出缓冲"。
- **失败无副作用**：第一遍计数失败时不分配，`out_*` 不动；第二遍不会失败（同一输入、同一函数、缓冲已到位）。
  序列化只读：源 `bits` 的引用计数不变，没有临时值需要回收。parse 的失败路径相反会建到一半——
  已建节点全部 `release`，`dst` 不动（§4.4 第 4 条以 `mn_coll_live_nodes` 钉住）。
- **对照用例跨过 4 KiB**（§4.4 第 3 条）：这是能验出 r1 与 r2 差异的那条用例。

### 4.6 实施回填（PLAN-1097 T-03c，2026-12-01）

实施中实测确认、并已按此落地的事实；与上文 r2 草案不一致处**以本节为准**。

**签名与表**

- `stringify` 与 `number_f32` 也收 `words`：运行时要拿叶子的描述符去比对一个即时 Cell 是 `I32`、`F32`、
  `F64`、`Bool` 还是 `Nil`，而这些指纹只有 lowering 知道。
- `has_key` 的键是**节点 handle**而不是 `(ptr, len)`：实测 MIR 里字面量键是 `DynPack` 出来的 `Dyn(TEXT)`，
  而 `str` 形参键是借用的文本视图——两种都由 lowering 归一到 `Dyn(TEXT)` 节点（文本键现场装一次、用完释放）。
- 类型表不只记字段名：**记录条目带每个字段的描述符，列表条目带元素描述符**。只记名字不够——记录/列表里的
  标量是裸的即时 Cell，没有描述符就分不清 `I32` 与 `F32`。
- **RECORD/LIST 节点要先绑定描述符**：状态车道此前不调 `mn_coll_type`，节点 `type_bound=false`、`type_fp` 全零，
  运行时无从查表。lowering 现在在 `fill_record_node`（记录装满后）与 `ListNew` 两处绑定。

**状态车道被 A 层暴露并补上的一处缺口**

- `Copy` 一个运行时持有的 Cell 槽（`Dyn`/`List`/`Object`）原先落在拒绝臂——`let v = json.parse(..)` 生成的
  正是它。r71 的 fixture 里这条指令排在 `stringify` 之后，从未被走到。共享验证器对 owned 槽的 `Copy` 只做读检查、
  不杀源，所以语义是**共享**：lowering 现在发 `mn_coll_share`（引用计数 +1，两个槽各扫各的）。

**共享验证器的既有规则（未改，A 层绕行）**

- 记录**形参**是借用视图，不在 `DynPack` 的"可擦除闭包"里（`mir.dyn.whitelist`）——`json.stringify(item)`
  的 `item` 必须是新建的记录，而不是形参。028 的真实路径本就如此（`copy_age_record_element`）。

**预算的实测阈值**

- "深度 256"不是嵌套层数。AV 的解析器说 256，但真正强制的是随后的擦除：每个容器占 **2** 个深度单位
  （盒 + 容器），容器里的叶子再占 **1**，全文超过 256 即拒。在 AV 自己的 `dispatch` 上实测：数组嵌套
  ≤128 接受、129 拒绝；对象嵌套 ≤127 接受、128 拒绝（最内层叶子是第 257 个单位）。A 层按同一记账实现。

**D-1097-17 是 A 层在 handler 里的实际门槛（重要）**

- 派发期间，**任何**文本缓冲的释放都会被 `owned_free` 推迟进状态根的 epoch 队列——包括集合节点内部释放的。
  解析出的值里有几个字符串，收尾时就占几个队列槽；而队列容量按模块的**静态**文本叶估计，解析值不在其中。
  所以一个字符串数超过估计值的文档能构建、能解析，然后在收尾以 `-31`（`ERR_QUEUE_FULL`）失败并回滚。
  用例 `a_parsed_document_with_more_strings_than_the_queue_estimate_fails_at_the_sweep` 钉住这一点
  （4 个字符串在预算内，120 层对象即溢出）。**在 D-1097-17 关闭之前，JSON 较多的 handler 不能实际运行**；
  该债务的优先级因此上调。深度边界的对象用例也因此只能用数组来验（见该用例的注释）。
- 另一个 `-31` 的来源须区分：集合运行时的 `OBJECT_MISSING` 也是 `-31`。判据是 epoch 溢出会打印 `QUEUE-OVERFLOW`。

**顺带发现（未在本层处理，候选债务）**

- 失败路径的回滚把状态根里的**隐藏 cell**（事件车道的每派发队列，其"长度"字段是哨兵值）当文本去
  `ac_rt_own_clone`，长度为负而失败（跟踪行 `RT-FAIL code=-2`）。带 `str` 载荷的 handler 失败时可见；
  状态车道原有的失败用例没有隐藏 cell，所以此前没暴露。回滚后那些隐藏 cell 的值是否正确尚未核实。
- `json.number-f32` 在 AGE 源面没有 callee（只由适配器直接发射），所以没有源级用例；lowering 臂已接，未验。
- `def_element_from_cell`（把文本节点落进 `str` 槽，`storage.get` 也走这里）本就有 4 KiB 固定栈缓冲——
  A 层的 `stringify` 不经它，但解析出的长字符串经 `DynTake` 落进 `str` 局部时会撞上。

**页级（WAVE2 p25，107 输入）**：84/107，与 p24 持平、无页转红。028 的 `palette_commands` 越过 json 段，首错前移到
`palette_search.palette_rank`——从借用的记录形参取 `str` 字段（`FieldGet`，D-1097-21）；025 越过 `json.stringify`，停在
`http.client/1 calls are outside the native surface`（B 层）；031 不动。普查还抓到一个单测漏掉的 lowering panic
（`has_key` 的文本键临时值经无返回的 `mn_coll_drop` 释放——运行时引用按符号缓存，同函数先声明过无返回形式时取到零个结果）；
已修并补回归用例 `has_key_with_a_text_key_lowers_after_a_void_drop_in_the_same_function`（撤修复即复现同一 panic）。

**证据**：`acmod_json_lane` 11/11；撤掉 lowering 的四个服务臂后 0/10（每条都是具名的 AC-HOST 拒绝）。
字节对照语料覆盖 `-0.0`、`0.1`/`1.5`/`2.0`、`1e308`、`5e-324`、`1e-400`、`2147483648`、`-2147483649`、
`9007199254740993`、`0.30000000000000004`、`1.0000000000000002`、转义、非 ASCII、重复键、空容器；
原生 `f32`（`0.1`、`16777217.0`、`-0.0`、`1.0`）、记录、`List<int>`；输出 288 KiB 与 1.15 MiB。

## 5. B 层设计方向（宿主态服务，另评审后实施）

实施与设计评审归 [PLAN-1172](../plans/1172-ac-host-stateful-services.md)。专项取 1097 已交宿主与 A 层阶段成果，向 1097 T-03 交付相关原页的正式服务和复验收据。

- **回调表**：`AcGuestEngine::load_package` 在装载成功后、首个 handler 之前，向模块实例注入一张
  `HostServiceTable { count, fn ptrs[], ctx }`（经模块导出的 `__ac_host_bind` 入口，一次性的、
  受回执约束的绑定）。模块内的 `PlatformCall` 对 B 族符号改为"查表→调用"，表未绑定即具名拒
  （`ac.host.unbound-service`），绝不静默。
- **合同**：每个服务声明签名（与 json 同，符号→签名一处声明）；调用带**每次调用的字节预算与截止**；
  **重入禁止**（handler 内再入同一服务＝具名错）；返回值按 A 层同样的 owned 纪律进槽。
- **同步取值**：`Http.get_json(url)` 这类同步取值在 B1 下由宿主在工作线程完成后回填——需要
  "挂起当前 handler 帧、恢复后继续"的能力，这与 **D-1097-11 的 await 桥是同一机制**，两者合并设计。
- **首批服务**（按页面盘点）：`back.api` 的 `get/post/put/patch/delete`（025）、
  `auto.widget.editor.cursor-line/col`（code-editor）、router、file。逐族登记符号与签名后再实施。
- **B 层必须定清的四件事（2026-12-01 评审意见）**：HTTP 回调与 `await` 可以共用同一服务接口，但仍要在 B 层的
  独立设计里逐项定清——① handler 帧的**挂起与恢复**（帧内 owned 槽在挂起期间归谁、恢复时如何重绑）；
  ② **取消**（挂起中被取消/超时后，迟到结果如何丢弃、已发生的副作用如何具名）；③ **关窗后的迟到结果**
  （实例已销毁时回调不得落任何槽）；④ **实例隔离**（两个实例的挂起请求互不可见、预算互不挤占）。
  未定清这四项之前不开工。
- **交付分工**：A 层有自己的交付出口，不依赖 B 层——先复验 028／031 的 JSON 路径；025 的 HTTP 行为仍由 B 层补齐
  （025 在 A 层之后只会越过 `json.stringify` 这一段，不会转绿）。
- **本设计不冻结 B 层细节**：§5 只是方向；B 层**另立计划、独立评审**（涉及装载契约、回执字段与宿主桥两侧）。

### 5.1 AGE 资源身份与初始化顺序（PLAN-1102）

图形宿主接收受检的 `age.map2d.load.v1`、`age.scene3d.load.v1` 与 `age.model3d.glb.v1`。
资源路径的授权、格式、上限与内容身份由同一 AGE 图形宿主判定。AC 的
state-root 接收各自的名义 record，字段为 SHA-256 与资源字节长。

既有 `ac.host.table/1` 保留原 27 个服务和调用方式。图形模块以
`ac.host.table/2` 声明新增两个服务。frame 布局相同。身份结果用类型字 5，
`a` 是借用的 64 个十六进制字节，`b` 是范围内的非负 i32 资源字节长。
回调提供 digest 至调用结束，机器模块将它拷入自己的拥有态。缺表、错误
版本、超长资源、错误结果类型与宿主拒绝均返回具名错误。

包含图形资源声明的模块按 `state.open → host.bind → init` 建立实例。
包模块按共享前门确认的依赖序初始化，其结果与组件初始化共用状态根事务。
成功才发布状态。失败回滚候选，已开启的实例可以在修复后重试或释放。
既有服务模块仍按原入口初始化后绑定。实际图形调用、设备与会话验收在
PLAN-1102 原入口执行。

只用上述资源服务的 root 模块可在 handler 回执声明 `candidate_entry`。
入口符号为 `acmod.candidate.<ordinal>.v1`，在原 handler 参数之后追加
`context: i64` 和 `callback: i64`，仍返回 i32 状态。空回调拒绝。机器
handler 成功后先以 `(context, state) → i32` 调用宿主。宿主可以用字段
读入口读取候选状态并准备渲染资源。回调期间不重入派发，也不发布视图。
回调返回负值或机器提交失败时回滚状态根。宿主只在入口返回成功后采用
准备好的渲染结果。原 handler 入口与两版宿主表的帧保持原契约。

原 PBR 与 CLIP 表达式以 `scene_reads` 登记行、属性、元组轴、类型和
版本化符号。读取入口以同一状态根求值，使用 `(state, out, cap) → i32`。
Int、Float 与 Bool 成功写入四字节。Float 采用原 f32 位形，Bool 为 0/1。
Str 沿已有 text thunk 拷贝拥有态字节并释放源缓冲。宿主在候选回调内读取
候选值，在事务外读取已提交值，两者用同一组选定的源表达式。

MAP 的普通作者图形函数可由 `graphics_hook` 绑定到机器回调。绑定表
`ac.host.table/3` 保留前两版服务编号及旧调用的帧，在 2D 图形算法调用
使用独立的扩展帧，支持六个入参和八个 32 位结果字。查询结果由共享的
`Cast2D` / `Sweep2D` 字段表校验并写入名义 record。策略、查询预算、
token 世代及实机算法仍由同一图形宿主判定。回调读取本 Tick 的候选地图，
其移动和绘制效果在 GPU 准入与机器事务都成功后一起发布。没有显式
`Life.Tick` 的源码也走同一候选事务，由宿主触发作者回调。

`ac.host.table/4` 保留前三版服务的编号和帧，追加 `model3d.glb` 的
`(str) → Model3D`。它按同一身份帧返回原 GLB 内容的 SHA-256 和字节长度。
Gallery 静态模型的路径相对于源码闭包解析，约束在同一生成产品内。渲染
器与 AC 资源宿主共用通过原 GLB 准入的几何数据。

## 6. 阶段与计划拆分

| 切片 | 内容 | 前置 | 清页预期 |
|---|---|---|---|
| **S1** | A 层运行时：`mn_json_*` 四函数 ＋ 预算；**第一步**是 Windows in-process 模块实链 `core` 的 `f64` `Display`/`FromStr` 并核对导入审计 | 本设计 r2 | 无（仅运行时） |
| **S2** | A 层 lowering（`JsonWords` ＋ 类型表）＋ `needs_collections` 判定 ＋ 定向用例 ＋ 负控 ＋ 容量用例 | S1 | **实测（p25）**：028 越过 json 段、首错前移到 `palette_rank` 的 `FieldGet`（D-1097-21）；025 越过 `json.stringify`、停在 `http.client/1`（B 层）；031 不动（缺口 2 在先） |
| **S3** | B 层独立设计（回调表 ＋ await 桥合并 ＋ §5 的四件事） | PLAN-1172 T-01 独立评审 | — |
| **S4** | B 层实施：装载绑定 ＋ `back.api` HTTP ＋ editor action ＋ 原页所需 router/file | S3，PLAN-1172 T-02～T-07 | 025、code-editor 及实际受影响原页 |

**2026-12-01 用户裁定**：保留浮点支持；Design 67 修订（r2）后**立即在 PLAN-1097 的 T-03c 实施 A 层**；
B 层另立计划、独立评审。

## 7. 边界与不做

- 不做 JSON5/注释/尾逗号（AV 不做，A 层不做）。
- stringify 不设调用方缓冲，也不设独立的输出上限（§4.5）；预算只取既有资源预算。
- A 层不扩展 native 的 `DYN_TAKE` 物化（R2b）：解析出的列表被取成具体 `List<T>` 仍得到 `DYN_TYPE`，另行立项。
- B 层不让模块直接导入宿主 DLL（B2 否决理由见 §3）。
- 不改变 `ac.state/1` 的 cell 表示与宿主读回协议（Design 66 §6b 的约束继续有效）。

## 8. 风险

- **R1 所有权/释放**：parse 产出的节点图必须恰好释放一次。门禁：往返用例在 release 后无泄漏
  （与 Design 66 L1 同款"覆盖释放恰一次"）。
- **R2 浮点拼写一致性（r2 更正）**：草案 r1 写"no_std 无浮点 `Display`/`FromStr`，须引入外部实现"——**前提有误**。
  `core` 本身就有 `f32/f64` 的 `Display` 与 `FromStr`；`text-runtime`（同为 `no_std` + `no_builtins`）已经用
  `core::fmt::Write` 格式化 `f32` 并链接进通过导入审计的模块。r2 的纪律是**先用 `core`**：实施时第一步就在
  Windows in-process 模块里实链 `f64` 的 `Display`/`FromStr`，核对模块导入仍只有 kernel32/bcrypt；
  再以 AV 的实际输出做逐字节对照，语料覆盖 `-0.0`、`f32`/`f64` 精度差、超出 `i32` 的整数、极端指数。
  只有实链证明 `core` 有具体障碍，才评估引入外部实现。
- **R2b 与 native Dyn 面的既有边界**：AV 的 `DYN_TAKE` 有**物化**语义（`List(Dyn)` 逐元素转 `List(elem)`），
  native 的 `mn_coll_dyn_take` 只做描述符精确匹配。所以解析出来的**列表**被当作具体 `List<T>` 取出时会得到
  `DYN_TYPE` 状态——这不是 A 层引入的，也不在 A 层关闭；A 层把标量叶子（`Str/I32/F64/Bool/Nil`）与对象读通，
  列表物化登记为 native Dyn 面的后续项。同理，非精确值 profile 下 `F64` 与 `I64` 共用 `numeric-immediate`
  指纹，是既有性质。
- **R3 转义差异**：手写转义须与 `serde_json` 的默认（非 ASCII 原样、不转义 0x7F）一致；以 §4.4(2) 的字节对照钉住。
- **R4 预算归属**：hosted 实例的预算计数是进程级还是实例级须与 `mn_coll_init_hosted` 现状一致，否则两实例互相挤占。
- **R5 与 D-1097-17 的叠加**：parse 一次可能产出大量文本节点，加剧延迟释放队列的容量压力；
  S2 的页级用例必须单次派发，并在记录里注明。

## 9. 评审记录

**r1（2026-12-01，用户评审）：`needs_revision`。** 结论：A/B 拆分合理；保留浮点支持。两条必改：

1. **浮点前提有误**——`no_std` 可以用 `core` 的 `f32/f64` `Display`/`FromStr`，`text-runtime` 已在用。应先用同一工具链
   实链验证，再以 AV 实际输出逐字节对照；只有实链证明 `core` 有具体障碍才评估外部实现。测试须覆盖 `-0.0`、
   `f32`/`f64` 精度差、超出 `i32` 的整数、极端指数。（→ §4.2、§8 R2）
2. **`stringify` 容量契约未写清**——4 KiB 固定缓冲会让一部分 AV 能序列化的值在 AC 提早失败。应改用受既有资源预算
   约束的输出，明确区分写入成功／容量不足／其他错误，验证失败时无部分输出、无状态改写、暂存值可回收；
   对照用例要跨过 4 KiB。（→ §4.5）

另：B 层另立计划、独立评审，须定清挂起/恢复、取消、关窗后迟到结果、实例隔离；A 层有独立交付出口，先复验 028/031，
025 的 HTTP 由 B 层补齐。（→ §5、§6）

**r2（2026-12-01）：按 r1 修订完毕，随修订实施 A 层（PLAN-1097 T-03c）。** 实施中实测并回填的两条结构事实：
Dyn 描述符须由 lowering 传入（§4.1）、RECORD 节点不带字段名故需字段名表（§4.1/§4.3）。
