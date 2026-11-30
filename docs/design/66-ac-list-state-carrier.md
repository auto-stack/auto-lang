# 66. AC 状态根的 `List` 状态载体（`ac.state/1` 扩展）

> Status: draft（2026-11-30，L2 设计；承接 PLAN-1097 T-03 实测：012/013/014/024 四页共用面，
> 登记为 D-1166-01）。本设计冻结"根车道如何承载 `List` 模型字段"的布局、所有权、释放与
> 宿主读回协议；实施拆分为 PLAN-1167 的切片。

## 1. 问题与实测

- 011/012/013/014/024 一类页面把 `List` 作为 `model` 字段（`var hourly = [ {…} ]`、
  `var cities [...]`、部件注入的 `st_todos`）。
- 现状：`ac.state/1` 根布局只承载 scalars（4/8B）、`str`（16B owned pair）与 record（flat + str offsets）；
  `acmod_state::layout` 对 `MirType::List` 报 `acmod.state.unsupported-carrier`。
  状态化 lowering 的 `slot_rep` 也把 `List` 归入具名拒绝面。
- 用途实测（源码级，2026-11-30）：
  - 012 `cities`：仅 `for c in .cities` 视图遍历（读）；
  - 024 `seed`：仅 `for d in .seed`（读）；
  - 013 `st_todos`：页面源码不直接引用（部件属性注入）；
  - 014 `hourly`/`daily`：视图遍历 + **handler 内 `= [ … ]` 整体重写**（读＋写）。
  - 元素形状：均为 record，且 record 内含 `str` 叶（如 `{ time, icon, temp, now }`）。
- 已有基础设施：容器值在私有 ABI 上按 `i64` handle 传递（PLAN-946）；集合运行时
  （`collections-runtime`，ABI `mn.collections.cell/3`）已有 descriptor/释放/元素访问路径，
  但**不在** `ac.state/1` 状态化车道的 slot 面内（那条车道只收标量/`str`/record）。

## 2. 备选

| 方案 | 内容 | 结论 |
|---|---|---|
| A：handle cell | 根 cell 存一个 `i64` handle（指向集合运行时的 owned 列表），释放走运行时 | **采纳**：元素布局/字符串所有权已有单一所有者，epoch 延迟释放可复用 |
| B：内联向量 | 根内直接放 `(ptr,len,cap)` 与元素缓冲，元素 `str` 再入 owned-leaf 表 | 否：等于把集合运行时复制进根布局，释放/重分配语义重复 |
| C：常量物化 | 只读页把列表读物化为初始化字面量，不设 cell | 否：014 在 handler 内整体重写；且"是否只读"是跨模块属性，判错即静默错误 |

## 3. 布局与所有权（方案 A）

- cell slot：8 字节，存 `i64` handle；`0` = 空列表（运行时约定），根零初始化即空。
- 所有权：cell **拥有一个引用**。`GlobalSet`（含 init/seed）先取新值再释放旧 handle；
  释放走既有 epoch 延迟队列（回滚未提交的分配、提交后按代次释放），与 `str`/record 叶同一纪律。
- `GlobalTake`（move 出）：允许，取出后 cell 置空并转移引用。
- 回滚：本代次内构造的 handle 由 epoch 回滚释放；被覆盖的旧 handle 只在提交点之后释放。
- 元素所有权由集合运行时统一管理（含元素内 `str`），根不逐元素释放——这是选 A 的核心理由。
- 元素形状准入：标量、`str`、record（含 `str` 叶）三种；其它形状（嵌套 `List`、可选、
  variant）**具名拒**（`acmod.state.unsupported-element`），不静默。

## 4. 宿主读回协议

现有 `acmod.field.<ordinal>` 帧只覆盖 4/8/16 字节标量/`str`。列表 cell 新增两条帧（沿用
`state, out, cap, status` 的 status-first 形状）：

| 帧 | 参数 | 语义 |
|---|---|---|
| `acmod.field.<ordinal>`（列表） | `(state, out, cap, status)` + `out` 解释为 `i32` 长度 | `written = -len` 探测、`written = len` 读长度；长度 0 合法 |
| `acmod.list.<ordinal>.elem` | `(state, index, out, cap, status)` | 拷出第 `index` 个元素：标量 4/8 字节、`str` 为 `(ptr,len)`+字节、record 为 flat 拷贝（`str` 叶按记录内偏移再拷出） |

- 逐元素顺序读，宿主按 `len` 预分配；`index` 越界 = 具名 status（`-3`），不越界读。
- **record 元素（T-02b，2026-11-30 冻结为下述形状）**：字段 Cell 逐个经 `mn_coll_field_get`
  取出；标量按 MIR 记录布局偏移写入 `out[0..record_size]`，`str` 叶按**声明序**写在镜像之后，
  每叶为 `(u32 LE 字节长, UTF-8 字节)`。一次帧调用的答案为
  `needed = record_size + Σ(4 + len(str叶))`：`cap = 0` 探测得 `-needed`（status 0），
  `cap ≥ needed` 填充并得 `needed`。字段 Cell 在每条返回路径上都被释放（`mn_coll_drop`），
  运行时失败字进 `status` 且返回 `-1`。
- 回执扩展（**加法**）：`cells[]` 行对列表 cell 增
  `"elements": { "kind": "scalar|str|record|dyn|object", "type": ..., "width": n,
  "record_size": n, "offsets": [...], "fields": [{"name","kind","type","width","offset"}] }`
  与 `element_entry`；`fields` 为 record 元素的字段描述（声明序），宿主据此构造记录值。
  `ac.state/1` 不升版，旧宿主忽略未知键，新宿主按 `elements` 决定读回帧；无 `elements` 的
  列表 cell 视为不支持并由宿主具名拒（fail-closed）；`dyn`/`object` 元素仍具名拒。
  宿主值型：`AceStateValue::Record(Vec<(String, AceStateValue)>)`（字段按声明序；无
  component-initial/provider 载荷形式，与 `List` 同级 fail-closed）。

## 5. 失败语义

- 布局：未声明的元素形状 → `acmod.state.unsupported-element`（构建期具名拒）。
- 读回：缺 `elements`/长度不符/越界 → `acmod.call.rejected` 具名 status，旧值保留。
- 写回：`= [ … ]` 构造失败（元素分配失败）→ 负 status，cell 保持旧 handle（先释放后失败
  的回滚由 epoch 队列保证）。
- 不允许：把列表 cell 当标量读（宽度不符即拒）；把 `0` handle 当非空（空列表语义）。

## 6. 切片（PLAN-1167）

1. **L1 载体**：布局 slot + `GlobalGet/Set/Take` 的 List 分支 + epoch 释放 + 构建期具名拒；
   门禁：只读页（012/024）构建通过、宿主读回长度与元素（record 元素含 `str` 叶）。
2. **L2 写回**：`= [ … ]` 整体重写与元素构造（014）；门禁用例覆盖覆盖释放恰一次、回滚复原。
3. **L3 宿主状态面**：`AceStateValue::List`（或等价）贯通宿主读回与视图绑定；012/013/014/024
   在 WAVE2 oracle 进入通项；负控（越界、缺 `elements`、元素形状不支持）。
4. **规范沉淀**：`native-instance-state.md` 布局/ABI 增补、`component-package-wiring.md` §8 更新、
   D-1166-01 关闭；`ac.state/1` 保持加法兼容。

## 6a. 实施前实测（2026-11-30，T-01 预研）

- 标准状态化 lowering（`native/src/lower.rs`/`emit.rs`）**没有任何** `ArrayLit`/集合构造路径；
  容器值的构造/元素访问只存在于集合车道（`collections_lower`，ABI `mn.collections.cell/3`）。
- 因此 L1 除了布局/lowering 的 slot 面，还必须**把集合构造/访问桥进状态化车道**：
  `acmod` 的 support libs 目前只链文本运行时，需增加集合运行时的链接与导入审计 allowlist；
  `= [ … ]` 的构造、`.len`/索引读、`GlobalSet` 的旧 handle 释放都走该桥。
- 结论：L1 的实际范围＝"布局 + 集合桥（构造/长度/索引 + 释放）"，不是"只加一个 slot"。
  T-01 拆成 T-01a（slot/布局）与 T-01b（集合桥与链接），T-02 读回协议不变。
- **Cell 镜像更正（2026-11-30，T-01b 预研）**：集合运行时的 cell 是
  `Cell { bits: u64, owned: u64 }`（16 字节，`collections-runtime/src/lib.rs:137`），所有
  `mn_coll_*` 都以 `*mut Cell`/`bits: u64` 为参数。因此根 slot 是 **16 字节 Cell 镜像**，不是
  8 字节 handle；`is_list` 标记与 `LIST_CELL_BYTES=16` 已落（`28f22bd02`），字段帧在 T-02 前以
  `LIST_UNSUPPORTED_STATUS` 具名拒（不会按 str/标量误读）。
- **运行时 ABI（T-01b 端口规格）**：`mn_coll_list_new(dst:*mut Cell, cap:u64)->i32`、
  `mn_coll_list_len(bits:u64)->i64`、`mn_coll_list_insert(bits:u64, index:i32, src:*mut Cell)->i32`、
  `mn_coll_list_get(dst:*mut Cell, bits:u64, index:i32)->i32`、`mn_coll_drop(cell)`；全部
  `extern "system"`（WindowsFastcall），集合车道按 **导入** 声明（`declare_function(Import)`），
  故 AC 模块要么链 `ace_collections_runtime.lib` 静态解析，要么导入该 DLL 并扩
  `acmod_load::IMPORT_ALLOWLIST`——T-01b 取静态库（宿主已能传 `support_libs` 数组）。
  元素 Cell 约定：标量 `bits=值, owned=0`；`owned=1` 表示 `bits` 是受管节点（`mn_coll` 的字符串/记录
  节点），`owned` 其它值 `INVALID`。状态化车道的标量/`str` 槽位不是 Cell 形状，桥接需要一个
  临时 Cell 缓冲把元素按上述约定装填后再 `insert`。
- **T-01b1 实测（2026-11-30，`757ede258`）**：标量元素桥已通。落地要点：①`in-process` feature 把
  `mn_coll_abort` 的 `ExitProcess` 改为 `ud2`（AC 包裹层映射为负 status，宿主不死）；②collections
  静态库**内嵌** text runtime，因此 list-cell 模块只链 collections 库（正文库二选一），否则
  `ac_rt_*` 重复定义；③回执 `text_lib_blake3` 记录实际链接的支撑库身份。
- **T-01b2 落地（2026-11-30，`cb5569899`）**：`str` 元素经 `mn_coll_literal`（运行时复制字节，
  写 TEXT 节点）；record 元素经 `mn_coll_record_new` + `mn_coll_record_put`，字段按标量/`str`/
  嵌套 record 递归装填（`record_put` 取走字段 Cell）。读回方向（元素节点→宿主值）仍属 T-02，
  因此列表元素的 `ListGet` 只收标量（其余具名拒）。in-process 运行时由新工具
  `collections-runtime-inprocess` 提供（独立 target 目录，避免覆盖常规 collections 库）。
- **T-02 落地（2026-11-30，`10f64748d` + auto-ui `25a4c3a8`）**：长度帧 + `acmod.list.<n>.elem.v1`
  逐元素帧（标量/`str`），回执 `cells[].elements`；宿主 `AceStateValue::List` 读回标量/`str` 元素。
  文本节点字节经新增 `mn_coll_str_copy` 拷出。**record 元素**在读回与宿主两侧都具名拒（T-02b：
  宿主值型缺记录形式）；因此 013/014/024 的列表状态仍不可读回，012 的 `[]str` 可读回但 handler
  `for c in .cities` 需要非标量 `ListGet` lowering（T-03 一并做）。
- **T-03 实测（2026-11-30）**：List 返回/参数已按 handle 跨 ABI；四页在 1167+1097 合并分支上的首错
  分别是控制台 host-call（012）、`List<Dyn>`（013）、Dyn 槽位（014）、`Place(List)` 链（024）——
  都不是 list-carrier 本身，而是三条独立能力面；WAVE2 通项依赖它们。
- **T-03 更正（2026-11-30）**：012 `on_Init` 的首个 host 调用是 `auto.widget.storage.get.v1`
  （**PlatformCall**，widget-host 族），不是 console print——组件面根本没有 console print（那是
  exe 车道）。因此控制台桥对 012 无效并已回退；012 的缺口是 **AC-HOST 进程内 widget-host 服务**
  （storage/router/file），需在 Design 63 的宿主接缝上设计后再实施。拒绝面现在点名符号，
  `auto.widget.*` 具名为 AC-HOST 边界。
- **AC-HOST 存储实测（2026-11-30，未落地）**：`storage.set` 被适配层拒（生成文本引用 `unit` 类型与
  `eval` 语句，AGE 包面未绑定 Unit）；`storage.get` lowering 与链接可行（仅 kernel32 导入），但运行期
  返回 `ERR_SHIM=-6`——模块内存储服务的分配器/状态初始化纪律不成立。结论：AC-HOST 存储是独立设计
  切片（Unit 适配 + 运行时初始化 + 宿主存储语义），不宜以机会性桥接并入 1167 的列表工作。
- **T-01b 分组**：T-01b1 只做标量元素（`[]int`/`[]bool`/`[]float`）：ListNew/ListLen/ListPush/ListGet
  + 链接 + 释放；T-01b2 做 `str`/record 元素（`[]str`、`[]Row`）：元素装填需要文本/记录节点
  的 `owned` 互操作（与 T-02 的逐元素读回同构）——012 是 `[]str`、024 是 record 元素，
  所以构级门禁对 012/024 依赖 T-01b2。
- **T-01a 实测补充（2026-11-30）**：布局/准入/slot 面已收（`MirType::List` → 8B handle slot，
  窄车道具名拒），但最小 list-cell 组件的 init 必然发 `List<T>.new()`，在 `lower.rs` 的集合指令门
  被拒（ListNew/ListLen/ListPush/ListGet/ListSet/ListRemove/ListField*/Place*/Variant* 共 20 条）——
  T-01b 必须先翻这些指令（至少 ListNew/ListPush/ListLen/ListGet），并链接集合运行时、扩导入 allowlist，
  构级门禁才能开启。

## 6b. 委派给集合车道 lowering 的可行性评估（2026-11-30，架构转向评估）

**结论：不在本计划内切换，登记为后续 L2 设计议题。** 依据（实测/代码事实）：

- **ABI 形状不同**：集合车道（`collections_lower`）的**所有**槽位都是 16B `Cell`（`addr`/`bits`
  皆指针），全局经 `mn_coll_globals_open/frame_enter` 打开；状态根车道是**类型化槽位**
  （I32/I64/Pair/Agg）+ 根偏移 cell + status-first 包裹 + epoch 事务。单元级委派需要在调用边界
  逐参数/返回值做 Cell↔类型化转换（i32↔Cell、str pair↔text 节点、record 字节↔record 节点），
  还要为集合单元单独建立 frame/globals 纪律——不是"换一个 emitter"。
- **整程序委派**（方案 B：事件程序整体走集合车道、把状态根当 collections globals）更统一，但会
  改变 `ac.state/1` 的 cell 表示与宿主读回协议（cells 全变 Cell），属 ABI 契约变更，需 L2 设计
  批准，不能作为计划中期的实现替换。
- **当前增量移植的实测长尾**（每页各暴露一族）：012 → `av.text.scan/1`（文本扫描族）；
  013 → 未覆盖的 list/variant 指令（`St_ToggleTodo`）；014 → Object 面（`Object{..}` 槽位）；
  024 → record 元素宿主值型（T-02b）。这些都能逐族补齐，但族数在增加。

**决策**：本计划继续增量移植（已交付 list/place/Dyn/storage/clock 五族），并把"整程序委派"作为
`ac.state/2`（或集合原生宿主）方向的独立设计议题登记；切换前不得以半委派形态混用两套 ABI。

## 7. 风险

- 跨域 handle 生命周期（集合运行时对象 vs 根 epoch 队列）是唯一的高风险点：L1 必须用
  "覆盖释放恰一次 + 回滚后旧值仍可读"两条门禁钉住。
- 元素 record 的 `str` 叶偏移表必须与回执一致，否则宿主读回会越界读；L1 先走标量/`str` 元素，
  record 元素与偏移表在同一切片内完成（014 需要）。
- 视图绑定仍由 AV 投影驱动：L3 只承诺"AC 状态读回与 AV 视图取到的值一致"，不承诺在 AC 侧重写渲染。