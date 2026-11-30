# Design 65 · AC 原生模块的实例状态：owned 状态根与首参入口

2026-11-29，设计草案 r4（L2）。承接 [Design 63 §8](63-ac-autoui-native-host-seam.md#8-原生模块实例状态)
的初稿与用户 2026-11-29 r14 裁定（[PLAN-1097](../plans/1097-ace-ac-autoui-w2-and-age-host.md) Q-1097-04）：
`str` 状态载体单独立项，状态根作首参（B1）与 owned 状态一并设计，先用 B1 做原型，按实测冻结 ABI。

已独立评审三轮（r1 12 条、r2 复审 11 关闭 + 10 条新 findings、r3 复审 6 关闭 + 6 条细项）；r4 逐条修订，处置见 §12。支持状态以
current Spec 与正式交付为准，本文不含已实现声明。

## 1. 问题与目标

1097 r13 的 107 个 W1 构建探测输入中，**73 个**的首错是 `acmod.state.unsupported-carrier`：组件
`model` 里 `str` 类型的字段没有原生状态载体（D-1097-01；D-1097-01 现象段的 "72" 是 r9 旧数，r13
复跑为 73）。

字段形状普查（脚本与输出：`plan-artifacts/plan-1097/survey_field_types.{py,out}`，两条根
`auto-ui/examples/ui/**` 与 `widgets-gallery/src/front/pages/**`）：**组件源 179 个、145 个有
`model`；全部 `.at` 272 个、152 个有 `model`**，两口径的字段计数相同——`str` 478、`int` 134、
`bool` 113、`List` 20、`float` 18、`[]str` 13、`[]float` 4、`[]int` 3、`double` 2；record 形状
（`User`、`Article`、`Video`、`Todo`、`Note`、`GalleryItem`、`Card`、`Comment`、`DiskInfo`、
`ProcInfo`、`SegRow`、`FileManager*`、`CoreInfo`、`CollectionColumn`）绝大多数出现在 `List<T>`／
`[]T`／可选字段里；**独立 record 字段只有** `023-realworld` 的 `article_store.at`（`Article`、
`User`）与 `auth_store.at`（`User`），以及 `041-auto-edit` 的 `editor_store.at`（`list`）。
**先解决 `str`，record 只按原页实际用到的形状纳入。**

目标：一份 AC 模块产物在**同一进程内**服务多个实例，每个实例一份宿主持有的状态根；`model` 字段
（先 `str`，后按需 record）在根内按实例持久化，业务可读、写、覆盖与释放，宿主经版本化入口读回；
一实例的失败不影响另一实例，也不结束 Iced 宿主。

## 2. 已实测的事实

| 事实 | 依据 |
|---|---|
| 组件前门与 lowering 已把字段做成 MIR 全局：标量字段为标量载体，`str` 字段为 `Str`，record 为 `Record`（`RecordView` 归一为 `Record`） | `lowering/src/hir_adapter.rs:1565-1584`（`global_cell_ty`/`global_cell_index`） |
| 字段读取在 lowering 侧按**借用视图**生成（`str` 字段读成 `StrView`，不复制） | `lowering/src/hir_adapter.rs:2698,3257` |
| AV 车道就是逐实例的"状态根"：`ProgramSnapshot` 每实例一张 `cells: Vec<Option<GlobalValue>>`；`GlobalGet` 复制/借用、`GlobalTake` 移出并清空、`GlobalSet` 替换并**恰好释放旧值一次**；失败时 `with_global_transaction` 回滚整张 cell 表 | `av-core/src/program_snapshot.rs:104-130,256-281,1089-1111` |
| `GlobalTake` 在组件 lowering 里确实会被发射（`get_or_take` 访问子），并附 `GLOBAL_TAKE_CAPABILITY` | `lowering/src/hir_adapter.rs:6198-6202` |
| 原生 `Program` 车道的 cell 是**模块自己的导出数据**（每实例一份模块副本隔离），`global_address` 发 `global_value` 取导入数据符号地址；`admit_program_startup` 拒非标量载体与 `GlobalTake` | `native/src/lower.rs:3487-3512`；`native/src/emit.rs:551-588` |
| 文本运行时 `ac_rt_own_from_lit/clone/free` 负责 owned `Str` 的分配与释放，失败以空指针＋负状态经 out 通道返回；诊断默认打 `LIT`／`FREE` 轨迹；双释放打 `FREE-INVALID` 并计 `invalid_frees`；`ac_rt_summary` 给 live 计数 | `text-runtime/src/lib.rs`（`ac_rt_own_*`、`rt_fail`、summary） |
| **错误出口会杀进程，且不止一处**：`ExitProcess(70)` 来自同一个共享 trap 块（`lower.rs:544-553`），至少四类可达——`Terminator::LangFail`→`ensure_trap_block`（`:4446-4450`）、`negative_guard`→`branch_to_trap_on`（`:2435-2441`／`:2140-2164`，如 `ac_rt_own_from_lit` 等处）、checked 算术/转换守卫、console 拒绝块（`:571-583`，退出码 71；typed trap 探针 `:558-567` 仅 TrapProbe 模式）。已交付模块 `app.acmod.dll` 实测导入 `KERNEL32!ExitProcess` | `native/src/lower.rs`；`D:/autostack/plan-artifacts/plan-1097/window-ac/mod/app.acmod.dll` 的导入表 |
| collections 运行时 `mn_coll_abort` 清帧＋summary 后 `ExitProcess(70)` | `collections-runtime/src/lib.rs:2663-2690` |
| 每次 `Return`／trap 分支都跑 `emit_exit_sweep`／`sweep_live` 释放 owned 槽 | `native/src/lower.rs:4401-4452,2149-2164` |
| 已签发的 `state.mode: module` 用每实例模块副本得到隔离；`acmod_load` 只校验 DLL 级导入（kernel32/bcrypt），**不校验导入符号** | `docs/specs/auto-ac/component-loadable-module.md`；`native/src/acmod_load.rs` |
| `cranelift_sig_of_for`（及其 `emit.rs:72` 的 `cranelift_sig_of` 包装）是共享签名构造器，消费者：`emit.rs` 自身两处（`:835` 导入声明、`:896` 函数签名）、`acmod.rs:224`（回执帧）、`acmod_thunk.rs`（thunk 帧）、`sched.rs`、`native/tests/cases/platform_io_1039.rs`。`aac-bridge/src/execution.rs:435` **不是**签名构造消费者，它按自己的 `stateful` 变量选 `emit_program_unit_coff`（发射器模式选择） | 全仓 grep 实测 |
| `func_addr`／`call_indirect` 只出现在 closures 车道（另一 `LowerMode`），组件闭包当前不发射 | `native/src/closures_lower.rs:781,883-890` |

## 3. 状态根与入口（B1）

原型先验证 B1：**宿主持有每个实例的 opaque 状态根，状态句柄是所有有状态机器入口的首参**。

### 3.1 布局与生命周期

| 项 | 契约 |
|---|---|
| 布局所有者 | 模块。宿主只拿 `size`／`align`（`acmod.state.size.v1() -> i32`），按它分配零初始化块；布局与偏移不进回执 |
| 根的内容 | **根自身包含**业务 cell 表、每调用的**快照缓冲**与**epoch 状态**（当前调用已分配值的日志＋待释放队列＋队列容量上限）；`size` 覆盖三者，宿主不再另给第二个块；`init` 负责清零 |
| 队列容量与溢出 | 延迟释放队列的容量是根布局里的常量（`acmod.state.size.v1` 的口径含它）；**队列满时本次调用以具名状态失败并回滚**，绝不"立即释放"（那会破坏 §5.3 的回滚保证）。容量值由 B-2 按最坏一次事件写入量定 |
| 分配/释放 | 宿主按 `size`／`align` 分配零初始化块；`acmod.state.release.v1(state) -> i32` 逐 cell 释放 owned 值并清 epoch，幂等；宿主随后归还内存 |
| 初始化 | `acmod.state.init.v1(state) -> i32`：清快照／epoch 区、写声明初值、注册根内元数据 |
| 隔离 | 一块根对应一个实例；同一模块产物可同时服务多块根；**模块内不得有可变业务全局**——这不是靠审计保证，而是结构性的：`global_address` 被降到 `state + offset`，没有模块数据段可写（见 §3.3 与 §5.4 的符号审计只兜底导入面） |
| 关闭顺序 | 先停本代新调用、等在途结束，再 `release`；`release` 之后宿主**不得**再用该句柄（`acmod.state.invalid` 只在块仍归宿主所有时可判；用完归还内存后不再有检查，见 Q-65-06） |
| seed | `acmod.state.seed.v1(state, 字段形参…) -> i32`；无字段时为 `(state) -> i32`；契约与 init 同为状态化入口 |

### 3.2 入口帧（原型期定案，实测后冻结）

| 入口 | 帧 | 说明 |
|---|---|---|
| `acmod.state.size.v1` | `() -> i32` | 根的字节数（含快照与 epoch 区） |
| `acmod.state.init.v1` | `(state: i64) -> i32` | 状态 |
| `acmod.state.seed.v1` | `(state: i64, 字段形参…) -> i32` | 状态 |
| `acmod.state.release.v1` | `(state: i64) -> i32` | 状态；幂等 |
| `acmod.call.<ordinal>.v1` | `(state: i64, 载荷…) -> i32` | handler／文本叶求值；返回值只有 `0` = 成功与负值 = 具名状态两种含义 |
| `acmod.text.<n>.v1`（thunk） | `(state: i64, out: i64, cap: i32) -> i32` | 文本叶的宿主可调出口加状态首参。返回值与今天同形：`>= 0` 长度、`-len` 容量不足、`i32::MIN + code` guest 失败；**文本叶的内部 status 折进 `i32::MIN + code`**；thunk 帧里只有首参 `state`，**不再额外加 status 字**（否则与 `read_text` 的既有编码冲突） |
| `acmod.field.<ordinal>.v1` | `(state: i64, out: i64, cap: i32, status: i64) -> i32` | 读回一个字段。返回值只有两种含义：`>= 0` = 写入的字节数（标量 4/8，`str` 为长度），`< 0` 且 `status == 0` = 容量不足（返回 `-len`）；错误一律写 `status`（`*mut i32`，0 = ok、负 = 具名状态），此时 i32 返回值无定义（调用方只读 `status`）。标量读同样忽略 `cap`（不足 4/8 字节由 `status` 报 `acmod.field.capacity`）。与文本运行时的 out 通道约定同形，避免 `-len` 与状态码混用一个字 |

回执新增 `state { mode: "root", abi: "ac.state/1", size, align }`；`cells[]` 只保留 `name`／`type`／
`field_entry`（读回入口序号），不含偏移。回执版本见 Q-65-01。

### 3.3 闭包内的状态透传

每个有状态函数（init/seed/handler/文本叶及它们调用到的辅助函数）在机器 ABI 上多一个**前导
`I64` 状态参数**；`global_address` 由"导入数据符号"改为 `state + offset`。调用点把自身的状态参数
传给被调方；跨单元调用同形（单元符号不变，ABI 只多一个前导字）。

**签名构造要显式带模式**：`cranelift_sig_of_for`（及其 `emit.rs:72` 的 `cranelift_sig_of` 包装——
`acmod.rs` 与 `acmod_thunk.rs` 都经它取帧）的每个消费者都要接受"是否状态化"并在状态化时加前导
字——`emit.rs` 的两处内部使用（导入声明 :835、函数签名 :896）、`acmod.rs` 的回执帧、
`acmod_thunk.rs` 的 thunk 帧、`sched.rs`，以及测试消费者 `native/tests/cases/platform_io_1039.rs`。
native 之外的 `aac-bridge/src/execution.rs` 不走签名构造器，它按 `stateful` 变量选
`emit_program_unit_coff`（旧 Program 车道）；**那个 `stateful` 与本文的"状态化"不是一回事**，
必须显式钉在旧模式上（D-65-19）。任何一处漏传都会让回执帧／thunk 帧与真实签名不一致。

**准入**：新车道有自己的准入函数 `admit_stateful_module`（替代 `admit_program_startup` 在状态化
车道的判定）。**层次纪律**：状态字只加在**机器 ABI**上，MIR 签名不变（`MirInstr::Call` 的 dst、
`sig_of`、`mir_verify`、`split_units` 都不动）——因此 MIR 层 initializer 仍是零参 `() -> i32`
（`admit_program_startup` 今天的那条规则原样保留），机器侧由生成代码给它补前导 state 字。四项判定：
① 每个 global 必须有载体——标量为标量字，`str` 为 owned 句柄（§4），record 为块内布局；
② initializer 在 MIR 层零参 `() -> i32`、机器层 `(state) -> (status, value)`；
③ **接受** `GlobalTake`（旧车道拒它），并要求它只出现在 `mutable` cell 上；
④ 状态化闭包里不得出现 `func_addr`／`call_indirect`（回调会丢状态；组件闭包当前不发射它们，只有
closures 车道有），且不得存在任何模块数据段业务 cell。
**init 链的调用方**：导出的 `acmod.state.init.v1` 入口（带 state 首参的生成包装）按 MIR 的 init
顺序调用各零参 initializer（机器侧把 state 传给它们），随后返回 status；宿主只调导出入口。

原型要测量两件事：

1. 闭包降级范围——多少函数真的需要状态（只读常量的文本叶是否可脱离状态）；
2. 单元切分、缓存键与 fingerprint 的新增轴（状态 ABI 必须进单元身份，见 R-3）。

## 4. owned 值语义（先 `str`）

| 动作 | 语义 | 释放/take 顺序 |
|---|---|---|
| 声明初值 | `init` 为每个 `str` 字段建 owned 值（字面量经 `ac_rt_own_from_lit`） | 归根所有 |
| 读（`GlobalGet`） | 返回**借用视图**（`StrView`，ptr＋len，不复制），有效期到该 cell 下一次被写或根被释放 | 不释放 |
| 写（`GlobalSet`） | 先按新值分配，成功后才替换，**旧值恰好释放一次**；分配失败保留旧值并返回状态 | 旧值释放一次 |
| 移出（`GlobalTake`） | 把 (ptr,len) 移交给调用方，cell 置空（ptr=0）；**被移出值的释放也走延迟队列**（§5.3） | 调用方负责，经延迟队列 |
| 根释放 | 遍历所有 cell，活着的一次释放 | 每个恰好一次 |
| 空值/Unicode/NUL | 空 `str` 合法（ptr=0,len=0 或 ptr 非 0,len=0）；Unicode 与内嵌 NUL 按字节长度处理 | — |

借用视图的失效规则要写进 Spec：**同一 cell 的写或根释放使此前取得的视图失效**；组件 lowering
不跨写持有视图（AV 侧同纪律，以它为对照）。

record 只按原页实际形状纳入（`User`、`Article`，见 §1 的出处），走既有的 `Record`／`RecordView`
与 field 级 copy/drop 语义；`List`／`[]T`／可选字段**不在首批**（要 collections 车道，见 §8）。

## 5. 错误出口：不得结束宿主进程

### 5.1 现状（评审 D-65-01 更正）

`ExitProcess` 不是一个"文本车道分支"，而是 `lower.rs` 里**一个共享 trap 块**的出口，至少四类可达：

| 可达点 | 代码 |
|---|---|
| 语言失败终结子 `Terminator::LangFail` | `lower.rs:4446-4450` → `ensure_trap_block` |
| 运行时负状态（如 `ac_rt_own_from_lit` 之后） | `negative_guard` `:2435-2441` → `branch_to_trap_on` `:2140-2164` |
| checked 算术／转换守卫 | 同一 `branch_to_trap_on` |
| console 拒绝（退出码 71）与 typed trap 探针（仅 TrapProbe 模式） | `:571-583`、`:558-567` |

已交付的计数器模块确实导入 `KERNEL32!ExitProcess`（§2 实测）。collections 车道的 `mn_coll_abort`
是另一处。**只处理文本那条分支不会去掉退出**，而且 §5.4 的符号审计一旦打开，会拒掉今天产出的
全部模块——所以顺序必须是"先把整块出口状态化，再打开审计"。

### 5.2 取舍

| 方案 | 做法 | 评价 |
|---|---|---|
| A · 状态化内部 ABI | 有状态闭包内每个函数**返回值首位**多一个 `status: i32`：标量/数值结果 `-> (status, value)`（`MirInstr::Call { dst }` 仍从 value 落 dst）、`Str` 结果 `-> (status, ptr, len)`、record 结果仍走尾随隐藏 out 指针 `-> (status)`；**只有导出的入口**（§3.2 `acmod.call`／`state.init` 等）把 value 丢掉、只回 status。调用点检查 status 并提前返回；trap 块**按函数的返回形状拆开**（不再共享一个块）：`Str` 函数返回零化 ptr/len、record 函数只返回 status；入口把 status 交回宿主。返回形状与 §3.3 的参数模式由同一个标志表达（`cranelift_sig_of_for` 的 returns 侧也要带它） | **采用**。不依赖 OS 机制，宿主栈良构；status 只有一个字（**不含源位置**，native 模块没有 span 表，见 D-65-08） |
| B · OS 级非局部返回 | 模块发 `RaiseException`，宿主装 VEH 并用 `RtlRestoreContext` 回入口 | 不采用。guest 栈帧被丢弃，资源清理靠猜 |
| C · 首批只跑不会失败的路 | 不做错误出口 | 不采用。用户已裁定必须先解决 |

**每个新的错误返回路径都必须跑 `emit_exit_sweep`／`sweep_live`**（D-65-07）：`Return` 与 trap 分支
今天由它们释放 owned 槽；状态化返回若绕开，每次失败调用都会漏。

### 5.3 事务与失败语义

| 项 | 契约 |
|---|---|
| 存储 | 快照缓冲与 epoch 状态在根内（§3.1），一块根一份 |
| 运行时 API（新增） | 文本运行时现在没有事务概念：`ac_rt_own_free` 立即释放、账本是进程级静态量。本设计需要
`ac_rt_epoch_begin(root_epoch: *mut u8)`／`ac_rt_epoch_commit()`／`ac_rt_epoch_rollback()`，并把"当前
epoch"放在运行时的一个**全局指针**（不是线程局部：文本运行时是 `no_std`、无 CRT、状态都在 `static mut`）。
**前提**：宿主对一份模块的派发是单线程串行的（桥在写锁内、窗口线程一个），该前提写进 Spec；入口序言
设置、所有出口清除。此后 `ac_rt_own_*` 的分配记入当前 epoch，`ac_rt_own_free` 在当前 epoch 里改为入队
（队列在根内，§3.1）、无 epoch 时立即释放（既有 PE 车道不变）。这套 API 属 B-2 的交付项，不是既有能力 |
| 调用事务 | 有状态入口的序言把 cell 表拷进快照、清 epoch；成功提交（丢弃快照与 epoch），失败回滚 |
| 回滚 | 恢复快照；回收本 epoch 内的全部分配；epoch 的**延迟释放队列**里待释放的值（来自 `GlobalSet` 的旧值、以及 `GlobalTake` 之后被移出值的释放）在提交时才真正释放，回滚时丢弃队列并保旧值 |
| take-then-fail | **取走的句柄在失败回滚时仍然有效**：被移出值的释放走延迟队列，所以回滚恢复 cell 指针时不会指向已释放内存（D-65-03） |
| 失败后 | 根停在**上一次提交**的状态；入口返回具名状态；宿主把它变成 `errors[]` 一条，继续渲染 |
| 初始化失败 | `init` 是入口：失败即回滚；宿主调 `release`（幂等）回收整块根并让该实例停用，**其他实例与宿主不受影响** |
| 嵌套调用 | 首批只保证入口级事务（Q-65-03） |

`emit_exit_sweep` 在状态化返回路径上释放的是**本函数栈上的 owned 槽**，与根内 cell 的延迟队列互不
重叠；两者都由第 5.2 节的返回路径覆盖。

### 5.4 进程内模块的导入审计

状态化模块的导入符号表**禁止** `ExitProcess`／`mn_exit`（两者都来自白名单 DLL，DLL 级审计抓不到）。
把 PE 导入审计从"DLL 白名单"扩到"符号级拒绝表"，作为装载期拒装面的一部分；**只在 5.2 的状态化
返回落地后启用**（否则会拒掉现产出的模块）。

## 6. 原型与验收（B1 先做，B2 作对照）

**第一批原型需要一个新的两级探针宿主**：今天没有任何载体能给一份模块分配两块根（`acmod_load` 只
被 ace-native 自己的测试和 auto-ui 的 `AcGuestEngine` 用，后者是进程内且绑 Iced）。B-1 的交付里
包含一个独立进程的探针（`ace-native` 的 example／bin：建状态化模块、分配两块根、调 init／handler／
field 读回、close），错误出口与进程内宿主的验证放在状态化返回落地之后再做进程内真跑（D-65-06／
D-65-14）。原型与批次的对应见 §8。

| 原型 | 内容 | 验收（独立 oracle） |
|---|---|---|
| P1 状态根与入口 | 最小计数器（只有 `int` 字段）在同一模块上跑两块根（进程内 exe 载体，两份根） | 两实例 `(2,1)` 互不串；`read` 入口逐字段读回；错模式／错帧／未解析导出在机器码之前具名拒；`release` 后宿主不得再用该根（Q-65-06） |
| P2 `str` 字段 | 001-helloworld 的 `theme_name` 类页面：读、写、覆盖、take | 覆盖后旧值**恰好释放一次**；take-then-fail 回滚后句柄仍有效；判据用 `ac_rt_summary` 的 `invalid_frees == 0`、`live_bytes` 回到基线、逐 id 的 `LIT`／`FREE` 成对（D-65-11：只看 LIT/FREE 配对抓不住双释放，双释放打 `FREE-INVALID`）；读回内容、空值、Unicode、内嵌 NUL；借用视图失效规则 |
| P3 错误出口 | 受控失败（文本分配失败或注入的负状态），**先在 exe 载体上**验状态化返回，再在进程内模块上验 | 模块**不导入** `ExitProcess`（符号级审计 + PE 导入表实读）；失败入口返回具名状态；根停在上一提交；**宿主继续渲染下一帧**；另一实例照常 |
| P4 初始化失败 | 第二实例 `init` 失败 | 该实例 `release` 后停用；第一实例状态不变；宿主存活；无泄漏（运行时 summary 回到采样基线——计数是进程级的，基线在用例前后各采一次） |
| P5 卸载 | `release` 两实例 | 每个活着的 owned 值恰好释放一次；二次 `release` 幂等；重新 `init` 取新代 |
| P6 B2 对照 | 同一批页面用"每实例模块副本"（已签发的 `state.mode: module`） | 记录闭包降级范围、隔离、错误恢复与卸载的差异，作为 ABI 定案的对照 |

原始证据按资源标识记录：`ac_rt_summary` 的 `invalid_frees == 0` 与 `live_bytes` 基线、逐 id 的
`LIT`／`FREE` 成对、`MN-COLL` summary 的 live 归零、`errors[]` 与状态读回。所有"宿主仍存活"的
结论都在真窗或进程内宿主里验证。

## 7. 风险

| ID | 风险 | 缓解 |
|---|---|---|
| R-1 | 闭包内 ABI 变更波及单元切分、跨单元调用 | 只在新 `LowerMode`；既有车道与 AV 不动；原型先量闭包降级范围 |
| R-2 | 借用视图跨写持有导致悬垂 | 规则进 Spec；以 AV 对照复验；P2 负控写"视图后写同一 cell" |
| R-3 | 单元缓存／fingerprint／manifest 未含状态 ABI → 缓存串味 | 状态 ABI 作为身份轴进单元键与 fingerprint；A09' 恢复按新轴核 |
| R-4 | 事务快照/回滚与延迟释放队列有漏洞（双释放/漏释放，含 take-then-fail） | 资源标识级证据（`invalid_frees`／`live_bytes`／逐 id 配对）；P2/P4/P5 各带反例 |
| R-5 | record 形状多样，字段级 copy/drop 语义踩坑 | 首批只纳入 `User`/`Article`，按 AV 对照；扩面另行评审 |
| R-6 | 事务只到入口级，深层失败留下部分业务语义（一次事件写了多个 cell） | 回滚到上一提交；Spec 写明"一次事件要么全提交、要么全回滚" |
| R-7 | 签名构造器多消费者（含 `aac-bridge`）漏传模式 | §3.3 列全消费者；回执帧与 thunk 帧由同一次构造产出；加一条"帧自洽"测试 |

## 8. 分批交付（供评审后编号的实施计划）

**载体**：B-1、B-2 在 B-1 交付的**独立进程双根探针宿主**上验证（不是既有载体——今天没有任何载体
能给一份模块分配两块根）；B-3 落地状态化返回后，才把状态化模块接入进程内宿主（B-5）。

| 批 | 交付 | 原型 |
|---|---|---|
| B-1 | 状态根、入口帧、`acmod.state.*`、闭包状态透传（标量）、签名构造的模式参数、**独立进程双根探针宿主** | P1 |
| B-2 | `str` 字段的读/写/移出/释放、借用规则、延迟释放队列（根内，含容量与溢出）、**文本运行时的 epoch API**（探针载体） | P2 |
| B-3 | 状态化内部 ABI 的错误返回（整个 trap 块集合）、事务快照/回滚、`emit_exit_sweep` 覆盖、导入符号审计启用 | P3（先 exe 后进程内）、P4 |
| B-4 | record（`User`/`Article`）与根释放全覆盖 | P5 |
| B-5 | 宿主接入（`AcGuestEngine` 读根模式：分配根、读回入口、关闭释放）与原页复验 | P6 对照；1097 T-03 消费 |
| 后续 | `List`/`[]T`/可选字段（collections 车道）、窗口 `Str` 载荷产者、组件包导入（D-1097-03） | 各自立项/归属 |

## 9. 边界与不做

- 不改 MIR/ABC 指令集形状；不做 JIT；不把 `iced::Element`、Rust trait/闭包、`String` 借用布局跨 ABI。
- 不改 AV 车道与 A2R 车道；不把 AV 结果回填为 AC 结果。
- 首批不做 `List`／`[]T`／可选字段与窗口 `Str` 载荷产者；record 只纳入原页实际形状。
- Linux 腿按 2026-11-14 裁定不在 Windows 环境跑。
- 不替代 1144 的直接 AC 语言缺口修复。

## 10. 未决问题

| ID | 未决 | 关闭条件 |
|---|---|---|
| Q-65-01 | 回执版本：扩 `ac.mod/1` 的状态块，还是状态化产物单独 `ac.mod/2` | **已关闭（B-1，PLAN-1165）**：`ac.mod/1` 不变，加 `module.state_mode`＋`state{}`；装载器按模式分派 |
| Q-65-02 | 读回形状：每字段一个 `acmod.field.<n>.v1`，还是一个表项；长字符串分块 | **已关闭（P2 实测）**：每 cell 一个 `acmod.field.<n>.v1`；标量 4/8、str 单发（短缓冲 `-len` 由宿主按长度重试）、record 字节镜像；`status` 分离错误与容量 |
| Q-65-03 | 事务深度：入口级（推荐）还是嵌套调用各自事务 | **已关闭（P3 实测）**：入口级（`acmod.call.<n>.v1` 包装），嵌套共享；队列满 = 具名 `-31` 并回滚 |
| Q-65-04 | record 是否进首批（独立 record 字段只有 023-realworld 两处与 041 一处） | **已关闭（B-4）**：User 形（str＋标量）进首批并探针绿；Article 形与嵌套字段写随包导入面（D-1097-03） |
| Q-65-05 | `mn_coll_abort` 的状态化只做新车道，还是全部车道统一 | **已关闭（B-3）**：只做新车道；模块模式保留 `ExitProcess`，导入审计按 `state_mode` 限定根模式 |
| Q-65-06 | `release` 之后宿主归还内存，无效句柄无法再判——是否保留一块"墓碑"记录已释放句柄 | **已关闭（B-3）**：不保留墓碑；契约为"release 后宿主不得再用该根"，`release` 幂等 |

## 11. 与 1097 / 985 的回接

按 Case/check 把 107 个构建探测输入对回 985 已签的 W1 分母（35 示例、70 页）；逐页复验保留原源与
独立预期，逐行记录通过、仍拒绝或推进到下一首错，构建结果与真窗运行结果分列。`use` 首错的 15 页
沿 D-1097-03（组件包导入）独立推进；窗口 `Str` 载荷按原页需求在 1097 的差额表具名跟踪。1097 T-03
在状态能力、包接线与其他所需结果正式交付后完成 W2。

## 12. 设计评审记录

**2026-11-29 r1 评审（独立）**：结论 `needs_revision`。事实表逐条在代码位置复核通过，字段普查
复现一致；修订集中在错误出口与事务。处置：

| Finding | 处置 |
|---|---|
| D-65-01（阻断）退出面被低估 | r2 §2／§5.1 改为共享 trap 块 + 四类可达点，并引实测导入表；B-3 覆盖整块，审计在状态化返回之后启用 |
| D-65-02 快照/epoch 无存储 | r2 §3.1：二者在根内，`size` 覆盖，`init` 清零 |
| D-65-03 take-then-fail 双释放 | r2 §4／§5.3：`GlobalTake` 的释放也走延迟队列；P2 增 take-then-fail 用例 |
| D-65-04 读回通道歧义 | r2 §3.2：`status` out 指针与 `-len` 分离，沿用文本运行时 out 通道约定 |
| D-65-05 签名构造共享消费者与函数地址不变式 | r2 §3.3：列全消费者（含 `aac-bridge`）；状态化闭包拒绝 `func_addr`／`call_indirect` |
| D-65-06 批次顺序与"先解决退出"矛盾 | r2 §6／§8：B-1/B-2 在 exe 载体跑，B-3 之后才进程内 |
| D-65-07 退出清扫未覆盖新返回路径 | r2 §5.2：每个错误返回路径跑 `emit_exit_sweep`／`sweep_live` |
| D-65-08 源位置过claim | r2 §5.2：状态只有一个字，不含源位置 |
| D-65-09 交叉引用/结构不变式/seed | r2 §3.1 改为结构性论证；§3.2 补 `seed` 帧；点名替代 `admit_program_startup` 的准入 |
| D-65-10 `acmod.state.invalid` 只在宿主持有期有效 | r2 §3.1 关闭顺序行 + Q-65-06 |
| D-65-11 判据用错标记 | r2 §6：`invalid_frees == 0`、`live_bytes` 基线、逐 id 配对；P4 前后采基线 |
| D-65-12 普查数字无出处、72/73 不一 | r2 §1：引普查脚本与输出；73 为准，D-1097-01 的 72 注明是 r9 旧数（并在债务文件更正） |

**2026-11-29 r2 复审（独立）**：11/12 关闭，D-65-05 部分关闭；新增 D-65-13～22。r3 处置：
D-65-13（epoch 需运行时新 API）→ §5.3 新增"运行时 API（新增）"行，进 B-2 交付；D-65-14（双根探针
不存在）→ §6 开头改为"B-1 交付探针宿主"，B-1 行同步；D-65-15（status 位置与 record 结果形状）→
§5.2 明确返回首位 status、按返回形状拆 trap 块、returns 侧同标志；D-65-16（队列无上限）→ §3.1
新增容量与溢出规则；D-65-17（thunk 无 status 通道）→ §3.2 thunk 行明确 `i32::MIN + code` 折叠；
D-65-18（`acmod.field` 出错未定义）→ §3.2 行补"错误时 i32 无定义、只读 status"与容量状态码；
D-65-19（`aac-bridge` 的 `stateful` 同名）→ §3.3 钉住该分支为旧模式；D-65-20（工作树无关改动）→
本设计提交只暂存本文与索引/指针/计划/债务；D-65-21（消费者清单错引与漏项）→ §3.3 改引
`emit.rs:72` 包装并补测试消费者、把 aac-bridge 改为发射器模式选择；D-65-22（替代准入未点名）→
§3.3 命名 `admit_stateful_module` 及其四项判定。**2026-11-29 r3 复审（独立）**：6 关闭、2 部分（D-65-14／D-65-21 的残留文字）、2 条 r3 引入的契约级
错误（D-65-24 标量结果被 status 吃掉、D-65-25 准入规则混层），另 D-65-23（`no_std` 用不了线程局部
指针）。r4 处置：D-65-23 → §5.3 改为全局 epoch 指针＋单线程串行的前提；D-65-24 → §5.2 标量 `->
(status, value)`、只有导出入口折成 status；D-65-25 → §3.3 加"层次纪律"（MIR 签名不变、state 只在
机器 ABI）并改写四项判定与 init 链调用方；D-65-26 → thunk 行措辞改为"不再额外加 status 字"；
D-65-27 → §8 载体改为新探针宿主；D-65-28 → §2 第 44 行把 `aac-bridge` 归为发射器模式选择。
r4 为待批准稿；实施计划在批准后编号。

**2026-11-29 r4 批准（独立评审）**：**approve**——六项细项全部关闭，r4 未引入新错；与代码事实
（前门、`admit_program_startup`、trap 块集合、`cranelift_sig_of_for`、文本运行时的释放路径与
`no_std`）一致。评审人未能核对的两点：本次提交的暂存清单（已按"只暂存本文与索引/指针/计划/债务"
执行）、未来 epoch API 的运行时行为（设计阶段）。
