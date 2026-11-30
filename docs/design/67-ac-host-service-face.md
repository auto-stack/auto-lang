# 67. AC-HOST 服务面：模块内值服务与宿主态服务（`ac.state/1` 的 host 服务层）

> Status: draft（2026-12-01，L2 设计；承接 PLAN-1097 T-03b 实测与 D-1097-13：025/028/031 三页的
> 首错都停在 `mn.unsupported.widget-host: auto.json.* needs the hosted widget-host service (AC-HOST)`）。
> 本设计冻结"状态根车道的宿主服务分两层、各自怎么落地"；实施按 §6 拆分。未经评审不得实施。

## 1. 问题与实测

- **现状**：状态化 lowering（`LowerMode::Stateful`）对 `PlatformCall` 只服务五个族——`storage.get/set`、
  `time.now-sec`（`lower.rs` 的 Stateful 分支），其余（含全部 `auto.json.*`、`back.api` 的 Http、
  `auto.widget.editor.*`、router/file）一律具名拒 `mn.unsupported.widget-host … (AC-HOST)`。
- **页面实测（WAVE2 p24，84/107；源码级盘点 2026-12-01）**：

  | 页 | 首错 | 该页用到的宿主面（源码计数） | 归层 |
  |---|---|---|---|
  | 028-launcher | `auto.json.stringify.v1`（`command_palette.palette_commands`） | `json.parse`×3、`json.stringify`×1、`json.has_key`×8（包）、`storage.get/set`×16、`ui.focus`×1（已落地） | **A 层** |
  | 025-sys-monitor | `auto.json.stringify.v1`（`api_kill_process`） | `storage.get/set`×13、`back.api`×2（Http 族） | **A 层** ＋ **B 层** |
  | 031-paint | `auto.json.parse.v1`（末段） | `storage.get/set`×2、`json.parse`×1 | **A 层**（另欠 D-1097-15 缺口 2） |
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
mn_json_parse(src: *const u8, len: i32, dst: *mut Cell) -> i32
mn_json_stringify(bits: u64, out: *mut u8, cap: i32) -> i32     // 返回写入字节数
mn_json_has_key(bits: u64, key: *const u8, key_len: i32) -> i32  // 0/1
mn_json_number_f32(bits: u64, a: u64, b: u64, c: u64, d: u64, out: *mut f32) -> i32
```

- **`mn_json_parse`**：`dst` 收一个 owned `Dyn` Cell（描述符按值形同构构造，与 `mn_coll_dyn_pack` 的铸造
  纪律一致）。失败时 `dst` 保持调用前的值（不半写），返回负状态码。
- **`mn_json_stringify`**：`bits` 是 Dyn/List/Object/Record 的节点 handle；`out/cap` 是调用方栈缓冲。
  容量不足返回所需长度（正数）且不写入——生成代码据此走"具名容量状态"而不是截断（与
  `mn_coll_str_copy`、字段读回的既有合同一致）。
- **所有权**：parse 产出的节点归 `dst` 槽所有，随槽的既有路径释放（`mn_coll_drop`/出口清扫/epoch 延迟队列），
  **不新增**释放点；stringify 只读，不改变 `bits` 的引用计数。
- **初始化**：与集合族共用 `mn_coll_init_hosted`——模块 touches 到任一 `mn_json_*` 即
  `needs_collections(module)` 为真（判定表需把新符号加进去，`acmod_state.rs`）。

### 4.2 行为合同（与 AV 逐项对齐，差异必须在此具名）

| 项 | AV（基准） | A 层 | 备注 |
|---|---|---|---|
| 对象 | `Value::Object`（文本键） | Object 节点，**插入序** | stringify 输出序与 AV 一致 |
| 数组 | detached List | List 节点 | |
| 整数 | 能落 i32 则 I32，否则 F64 | 同 | i64 整数走 F64（与 AV 同，保字节一致） |
| `null` | Nil | Nil 描述符 | 复用 r71 的零 Cell 形式 |
| 字符串 | detached Str | 文本运行时 owned 节点（`ac_rt_own_from_lit`） | 须校验 UTF-8；非法即具名错 |
| 转义 | `serde_json::to_writer` | 按同一规则手写：`"` `\` 用短转义，`<0x20` 用 `\b\f\n\r\t` 或 `\u00XX`，其余原样（含非 ASCII） | 见风险 R3 |
| 浮点拼写 | `format!("{x}")`（Rust 最短 round-trip） | **须逐字节一致** | 见风险 R2——no_std 无浮点 Display |
| 深度/节点/文本/调用预算 | 256 / 65 536 / 1 MiB / 64 KiB | 同值；超限＝资源错（负状态码），与 `-31 ERR_QUEUE_FULL` 一族 | 预算计数归属当前 hosted 实例 |
| 尾随内容 | 具名错 `trailing content` | 具名拒 | |
| `has_key` 非 Object | false | 0 | |
| 未知符号 | `json.unknown-symbol` | lowering 具名拒（不进运行时） | |

### 4.3 Lowering（`native/src/lower.rs`，Stateful 的 `PlatformCall` 分支）

- 四个符号加入 Stateful 匹配臂，与 `emit_storage_get/set` 并列：
  - `parse`：源文本取 `(ptr,len)`；`dst` 是 `Dyn` 的 Agg 槽 → `mn_coll_dyn_pack` 的"零占位"先落，
    再 `mn_json_parse(p, l, agg_addr(dst))`；负返回走 `ensure_status_fail_block`（回滚靠既有事务）。
  - `stringify`：源取 `list_bits`/Dyn handle；栈缓冲初值与 storage 同款（4096）；返回正数且 `> cap`
    时按容量状态失败（**不**自动二跑——避免无上界的栈分配；需要更大输出的页面具名登记）。
  - `has_key`：返回值 `icmp != 0` 归一到 bool 载体。
  - `number-f32`：返回写到 F32 载体。
- **只对 `VT::Dyn` 源放行**：stringify 的参数在调用点已 `coerce_dynamic` 成 Dyn；若到达 lowering 的是
  静态 Record（未擦除），沿用 AV 的"记录须带 checked 字段描述符"规则——mn 侧的记录节点带
  `mn_coll_record_put` 的字段名，可按名输出；无描述符则具名拒。
- **准入**：`json.value/1` capability 已在 `caps()` 里；装载侧不变（支持库导入已允许集合运行时）。

### 4.4 判别力要求

每个符号至少一条定向用例，且**回退运行时实现时必须红**：

1. `parse` 往返：`parse(stringify({a:1,b:[true,null,"x"]}))` 后 `has_key`、成员读、元素读逐一断言；
2. `stringify` 字节对照：同一输入在 AV（`av-core::json_value::dispatch`）与 A 层产出的字节**逐字节相等**
   （含浮点 `1.5`/`2`、转义 `"a\"b\n"`、非 ASCII、空对象/空数组）——这是 A 层与 AV 一致的唯一硬证据；
3. 负控：尾随内容、坏转义、深度 257、未知符号各一条具名拒；
4. 页级：028 与 031 在 WAVE2 oracle 上首错前移（不要求转绿——025 还卡 B 层）。

## 5. B 层设计方向（宿主态服务，另评审后实施）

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
- **本设计不冻结 B 层细节**：§5 只是方向，实施前需独立评审（涉及装载契约、回执字段与宿主桥两侧）。

## 6. 阶段与计划拆分

| 切片 | 内容 | 前置 | 清页预期 |
|---|---|---|---|
| **S1** | A 层运行时：`mn_json_*` 四函数 ＋ 预算 ＋ 字节对照用例 | 本设计评审通过 | 无（仅运行时） |
| **S2** | A 层 lowering ＋ 装载判定 ＋ 定向用例 ＋ 负控 | S1 | 028 首错越过 json；031 前移到 D-1097-15 缺口 2 |
| **S3** | B 层细化设计（回调表 ＋ await 桥合并） | 独立评审 | — |
| **S4** | B 层实施：装载绑定 ＋ `back.api` Http ＋ editor action | S3 | 025、code-editor |

S1/S2 体量小、无契约变更，可作为 PLAN-1097 的 T-03c 在本计划内完成（沿用 r43"T-03b 不另开计划"的裁定口径）；
S3/S4 改装载契约，**另立计划**。

## 7. 边界与不做

- 不做 JSON5/注释/尾逗号（AV 不做，A 层不做）。
- stringify 不做自动扩容二跑；需要更大输出的页面具名登记，另行决定栈预算。
- B 层不让模块直接导入宿主 DLL（B2 否决理由见 §3）。
- 不改变 `ac.state/1` 的 cell 表示与宿主读回协议（Design 66 §6b 的约束继续有效）。

## 8. 风险

- **R1 所有权/释放**：parse 产出的节点图必须恰好释放一次。门禁：往返用例在 release 后无泄漏
  （与 Design 66 L1 同款"覆盖释放恰一次"）。
- **R2 浮点拼写一致性**：集合运行时是 no_std，`core` 无浮点 `Display`/`FromStr`。要逐字节对齐 AV 的
  `{x}` 与 `parse::<f64>()`，需引入 no_std 的最短 round-trip 格式化与解析实现（如 ryu 类算法的 vendored
  移植）。**决策点（评审时定）**：vendored 移植 vs. 把"非 i32 数值"降级为具名拒（后者会让含小数的 JSON
  页面不通，只作兜底）。推荐前者。
- **R3 转义差异**：手写转义须与 `serde_json` 的默认（非 ASCII 原样、不转义 0x7F）一致；以 §4.4(2) 的字节对照钉住。
- **R4 预算归属**：hosted 实例的预算计数是进程级还是实例级须与 `mn_coll_init_hosted` 现状一致，否则两实例互相挤占。
- **R5 与 D-1097-17 的叠加**：parse 一次可能产出大量文本节点，加剧延迟释放队列的容量压力；
  S2 的页级用例必须单次派发，并在记录里注明。

## 9. 评审记录

（草案，待评审。）
