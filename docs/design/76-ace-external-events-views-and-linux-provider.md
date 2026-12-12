# ACE 外部事件、载荷视图与 Linux provider：ROS2 SDK 能力阶段设计

> **交付状态**　[1007](../plans/archive/1007-ros2-sdk-platform-and-provider-contract.md) 已归档。下文保留 C 批实施前的缺口和当时的探针记录。已落地的 Linux 装载、事件与视图见[平台规范](../specs/ros2-sdk/platform-and-provider.md)，普通 Auto 的 AV/A2R 使用方式见[工程入口](../specs/ros2-sdk/ace-tooling-and-packaging.md)。

confirmed r2 · 2026-12-08 · PLAN-1007 phase C（T-C00）。设计方向已经用户确认（r8裁定，见计划§9），实施按C01a→C01→C03→C02→C04→C05分步进行，每步独立复审；它扩展ACE核心，属于AGENTS的L2（先设计、再分步执行）。上游设计：[Design57](57-auto-ros2-sdk.md)（ROS2 SDK，§12数据路径）、[Design56](56-ace-m2-ffi-and-native-stdlib.md)（FFI与标准库）、[Design68](68-ac-native-scheduler-and-unwind.md)（原生调度与展开）。

## 1. 为什么需要

PLAN-1007的B批要把真实ROS2数据送进Auto程序。只读核查表明五项能力没有正式来源：

| # | 缺口 | 现状证据 |
|---|---|---|
| G1 | 语言级等待外部事件 | `await`只认任务应答端口；完成端口载荷仅`I32/Status`，且调度器没有消费它的opcode（`av-core/src/abc.rs:252-265`，`m2-scheduler.md:36-38`） |
| G2 | 外部线程事件进入宿主 | 同步回调槽是线程局部的，provider线程取不到（`av-core/src/foreign_exec.rs:152-210`）；规范为具名拒绝（`windows-x64-v01.md:41-43`） |
| G3 | 可跨`await`保活的大容量只读缓冲 | 借用仅限逐调用；单次运行输入预算1MiB（`foreign_exec.rs:27-29`）；仓内没有跨语句存活的字节缓冲类型 |
| G4 | Linux上的provider装载与构建 | 装载走`LoadLibraryW`（`abi/src/rust_provider.rs:315-336`），facade的provider链路为`cfg(windows)`（`auto-lang-ace-host/src/lib.rs:26-237`），`ac-build`无OS轴 |
| G5 | ROS2 provider面 | 仓内零实现；auto-bindgen只接受`&str`/`i32`/`bool`/`&mut [u8]`，没有只读字节切片（`auto-bindgen/src/rust_import.rs:682-813`） |

A08的原生计量给出了G3的硬约束：rclrs的idiomatic表示在接收方向每条消息多一次逐元素payload拷贝，RMW原生表示为0次。要达到Design57 §12.4“最多一次物化”，provider必须把RMW原生缓冲**原样**交给Auto，而不是先转成Auto能吃的现有类型。

## 2. 设计原则

1. **不让外部线程进入Auto。** G2不通过“放开跨线程回调”解决。外部线程只做一件事：向宿主登记“某端口已完成”。Auto代码随后在它自己的执行器线程上恢复执行。这样保留现行回调桥的全部不变量（单线程、不可重入、代次绑定）。
2. **端口只传小值，大载荷走视图句柄。** 端口载荷保持定长；图像/点云以“provider持有的只读视图句柄”传递，零拷贝，显式请求时才物化。
3. **复用既有机制，不另起一套。** 完成端口注册表`CompletionPorts`（代次、取消墓碑、late drop规则表）已是线程安全的，G1/G2在它之上扩展；HTTP的“启动→轮询→挂起”是现成的挂起先例。
4. **三lane一致或在设计中具名差异。** AV、A2R、native AC对同一Auto源码语义一致；做不到的写明。
5. **不绕过既有规范各自的review。** 每项能力落到对应的规范文档（m2-host、m2-scheduler、auto-abi、m2-build），由phase C自己的独立复审把关。

## 3. 能力合同

### 3.1 G1＋G2：外部事件端口

**中立合同**（`ace-foreign-contract`）：

- 端口载荷从`I32 | Status`扩为`I32 | Status | View(BufferId) | Unit`。`View`是§3.2的句柄，不内联字节。
- 新增事件源登记：provider声明一个`job`函数（物理形态`fn(ctx: i64, port: u64, args...) -> i32`），宿主调用它来**启动**一次异步工作并把端口id交给provider。provider在任意线程、任意时刻调用宿主导出的`ace_port_complete(port, value)`；宿主只接受“端口开放且代次当前”的完成，其余按既有规则表记为`DropLate`或`UnknownPort`。
- 取消、关闭、会话代次推进沿用`completion_disposition`：至多发布一次，恰好释放一次。

**语言面**：新增`__sched_await_port`内在函数与`MirInstr::SchedAwaitExternal`，配新的`SchedPark::AwaitExternal(port)`。挂起的链在端口的完成被发布后重新变为可运行。它同时覆盖两种用法：等待自己发起的异步调用（G1），和等待provider主动推送的事件（G2，典型是ROS订阅回调——由provider的executor线程调用`ace_port_complete`）。

**三lane落点**（插入点均已在代码中核实）：

| 层 | 位置 |
|---|---|
| 源 | `core/src/source/sched_desugar.rs:35-47`的`SCHED_INTRINSICS` |
| 降级 | `lowering/src/hir_adapter.rs:9583-9633` |
| MIR与校验 | `av-core/src/mir.rs:415-477`、`mir_verify`、`ownership.rs:927-955` |
| opcode | `abc.rs`（`0x4C-0x53`空闲）与`instr_spec.rs:880-892` |
| AV | `av.rs`调度指令区（`9177-9733`）、`is_scheduler_instruction`（`11085`）、唤醒通道（`11310-11346`） |
| native | `native/src/lower.rs:5389-5405`＋`sched-runtime`新增`mn_sched_await_external`；`emit.rs`的`admit_sched_unit`（`470-544`）当前拒绝调度单元携带foreign调用，需要有针对性地放行 |
| A2R | `a2x-rust/src/lower.rs:2749-2860`＋`sched_rt.txt` |

**必须先做的技术验证（C01a）**：`execute_sched`现在没有宿主线程、没有墙钟，全部链挂起时只会推进虚拟时钟或判定drain。外部端口既不是虚拟定时器也不是消息，因此要在“存在外部挂起且无可运行链”时改为在注册表的条件变量上等待。这改变了“虚拟时钟只在全体挂起时推进”的规则，需要先确认两点：`execute_sched`的挂起状态能否被安全地整体挂起/恢复；加入外部等待后虚拟时钟的确定性如何表述。**提议的表述**：外部端口是显式的非确定性来源；执行轨迹记录端口事件的先后次序，重放时按轨迹喂数据。未记录轨迹的外部程序不可重放，这是明示的语义而不是缺陷。

### 3.2 G3：provider持有的只读载荷视图

**物理形态**：`ForeignView { ptr: *const u8, len: u64, owner: u64, generation: u64 }`。`owner`是provider侧的对象id，`generation`绑定会话代次。

**Auto类型** `ByteView`（只读）：`len()`、`at(i)`（越界在读取前拒绝）、`slice(off, len)`（子视图，共享owner，范围在创建时校验）、`to_bytes()`（**显式物化**，一次拷贝）、`close()`。

**生命周期规则**：

- 视图由句柄持有，不借用调用栈，所以可以跨语句、跨`await`、进队列、传给另一个任务。
- provider保证缓冲在收到释放前有效；宿主保证释放**恰好一次**（显式`close`，或会话teardown/代次推进时统一释放），关闭后旧代次的访问具名拒绝。多任务共享同一视图时由引用计数决定何时通知provider，共享视图只读。
- 物化按字节计费。现有`MAX_RUN_BYTES = 1MiB`是针对“穿过FFI边界的输入字节”的防失控预算；视图本身不过边界、不拷贝，不计入该预算，而受新的**视图驻留预算**约束（同时存活的视图总字节数与个数，默认值在实施时按通用基线的4MiB样本确定并写成可配置常量）。`to_bytes()`的结果进入Auto侧已有的内存计量。

**为何不沿用idiomatic路径**：auto-bindgen新增只读`&[u8]`参数与`&[u8]`返回是行不通的——返回的切片活不过调用，而 idiomatic 的 `Vec<u8>` 转换正是 A08 测到的那次拷贝。provider应当用 RMW 原生消息直接构造视图。

**三lane表示**：AV新增`Value::ForeignView`（句柄存于宿主表，解释器里只存id与代次，不存裸指针）；A2R与native存同样的句柄结构，通过运行时函数取`ptr/len`。两条lane都不让裸指针进入Auto值本身。

### 3.3 G4：Linux上的provider装载

- 装载：`abi/src/rust_provider.rs`的`RawLibrary`与`load_provider`按平台分派，Linux用`dlopen/dlsym/dlclose`（`RTLD_NOW | RTLD_LOCAL`）；`av/src/foreign_source.rs`的非Windows占位（`414-424`）替换为真实实现。
- facade：`auto-lang-ace-host/src/lib.rs`中provider构建/准入/撤销链路从`cfg(windows)`放宽到`cfg(any(windows, target_os = "linux"))`；`run_sys_script`给出非Windows实现。
- 构建：`ac-build`的`TargetAxis`已经携带OS身份，`TargetKind`不动；新增Linux provider产物的身份与准入核对（soname、导出符号、依赖闭包）。
- **已知边界**：`sched-runtime`的Linux臂尚未适配（`linux-native-platform.md:68`），musl目标不能产出cdylib（`linux-validation.md:41-45`）。因此本项只承诺AV lane上的Linux provider；native/A2R在Linux上使用ROS provider留作具名缺口，不在本阶段声称。

### 3.4 G5：ROS2 provider面

一个带`auto-ffi provider`注解的Rust cdylib，内部拥有rclrs executor线程。职责：节点/订阅/发布/服务/action的创建与销毁；订阅消息以RMW原生表示存入provider侧注册表，经`ace_port_complete(port, View(id))`推给Auto；发布方向接收Auto物化后的字节或视图；QoS、参数、时钟按A批冻结的语义。接口生成（ROSIDL→Auto类型）属于PLAN-1008，本项只交付provider ABI与供其验证的最小样例（AddTwoInts服务、Image订阅与发布）。

**构建环境是未决项**：provider必须链接目标机上的ROS库，从Windows交叉编译Rust cdylib去链接Humble不现实。开发与A类探针在本机WSL构建（用户已裁定ROS只在WSL）；Autonix上的正式构建依赖发行侧提供ROS的Nix封装，属于1012。本阶段不承诺Autonix上的provider构建。

## 4. 分步与验证

每步独立提交、独立复审；前一步未过不进入下一步。实施在`plan-1007-dev`的worktree内，与ROS provider源码分开提交。

| 步 | 内容 | 正控 | 负控 |
|---|---|---|---|
| C01a | `execute_sched`可挂起性与虚拟时钟规则的验证（探针，不进产品） | 多链＋外部端口的确定性重放 | — |
| C01 | 事件端口合同、`SchedAwaitExternal`三lane、轨迹记录 | AV/A2R/native同一源码等价；取消后迟到完成被丢 | 重复完成、已关闭端口、代次推进后访问、取消与完成竞争 |
| C03 | `ForeignView`与`ByteView`、释放恰好一次、视图驻留预算 | 跨`await`存活、子视图、一次物化 | 关闭后访问、越界读取、超额驻留、共享帧写入 |
| C02 | provider线程经`ace_port_complete`推送；ROS回调线程不进入Auto | 推送被正确的任务接住 | provider线程直接调用回调桥仍被拒（现行拒绝保留） |
| C04 | dlopen装载、facade放宽、`ac-build`Linux产物身份 | Aunix VM上装载并调用一个无ROS依赖的provider | 错架构/缺符号/错代次装载被拒 |
| C05 | ROS2 provider ABI与最小样例 | WSL上Image订阅零额外拷贝（分配计量）、AddTwoInts往返 | QoS不兼容、类型错配、provider退出时的释放终态 |

**测试组**：按触面选`ace-foreign-contract`、`ace-av`、`ace-native`、`ace-a2x`、`ace-abi`、`ace-facade`、`case-ace-m2-scheduler-968`；不为合并跑全量AG/ACE套件。C04的Linux用例按2026-11-14裁定不在Windows环境执行，在Aunix VM单独跑；ROS provider用例是计划实验，按用户裁定在WSL跑。

## 5. 对既有规范的影响（merge时沉淀）

- `m2-scheduler.md`：新增`SchedAwaitExternal`与外部挂起；虚拟时钟规则补“外部等待不推进虚拟时钟”。
- `m2-host.md`：事件端口合同、`ace_port_complete`导出、视图驻留预算。
- `auto-abi/resource-and-callback-bridge.md`：`ForeignView`物理形态；明确“跨线程回调仍拒绝，改为事件＋恢复”。
- `auto-abi/windows-x64-v01.md`：需补Linux System V x86-64ABI下的同构帧（新增文件，不改已冻结的Windows ABI）。
- `m2-build.md`：Linux provider产物身份。

## 6. 风险与未决

1. **规模**：这是编译器核心的多lane改动（解析、降级、MIR、三套后端、校验），不是单计划一次会话能收尾的量；C01a的结果会决定G1是“加一个park”还是“重做调度循环的外部等待模型”。
2. **AV确定性**：外部事件是ACE里第一批真正的非确定性来源，轨迹重放的合同需要在C01a里验证可行。
3. **Linux provider构建**：Autonix上如何得到链接了ROS的provider没有来源；本阶段只覆盖WSL开发环境。
4. **native/A2R的Linux调度臂**未适配，ROS provider在这两条lane的Linux运行不在本阶段范围。
5. auto-bindgen的F0域（“至多一个`&str`”）需要为job函数与视图参数开一个新的、具名的形态，而不是放宽F0；具体注解语法在C01实施前给出样例并评审。

## 7. 用户确认的决定（2026-12-08）

四项决定均获同意，并附加以下边界：

- `CompletionPorts`已提供线程安全的完成登记；**执行器能否正确挂起并被唤醒尚待C01a证明**。C01a是隔离探针，不进产品；验收为无丢唤醒、无重复恢复、空闲时无忙轮询、关闭能退出，并记录外部事件与虚拟时钟的交错规则、验证同一输入轨迹可重放。若探针表明需要重构调度循环，先回报证据与方案，再定C01写入范围。
- 一次性完成端口至多交付一次；持续订阅使用**有界队列**，须明确积压时的丢弃与释放规则。
- Linux AV是phase C的**首批交付范围**；ROS2 SDK后续仍要对账A2R发布路径，Linux native/A2R缺口逐项登记。
- 视图须明确发布成功、拒绝、取消、丢帧、会话关闭、最后一个持有者离开各由谁释放。原生缓冲可保留时测SDK段零额外载荷复制；无法保留时允许一次受计量的owned物化（复制计量沿Design57 DP-03/04/06）。
- Autonix上链接ROS的正式构建、装包与复验交PLAN-1012。
- 本次确认覆盖phase C；B批实施与合并仍按原计划授权。

### 原 proposed r1 的四项问题（保留作记录）

1. G2用“外部线程只发信号、Auto在执行器线程恢复”替代“放开跨线程回调”——是否同意。
2. 允许C01a先做一个不进产品的探针来决定G1的实现路线。
3. G4只承诺AV lane的Linux provider；ROS provider的Autonix构建留给1012——是否接受。
4. 分步顺序C01a→C01→C03→C02→C04→C05，每步独立复审。

## 8. C01a探针结果（2026-12-08）

隔离探针：`experimental/ace/crates/av-core/src/av_ext_probe.rs`（feature `c01a-probe`，默认关闭，不进产品；分支提交5491f2c407）。它借用`ask`作“启动外部作业”、`await`作“挂起”，完成由另一线程经一个用`completion_disposition`分类的注册表送入；`av.rs`调度循环里的钩子全部`cfg`门控。十个用例（`av/tests/c01a_ext_probe.rs`）全绿，连跑5轮稳定。

**结论：不需要重构调度循环。** 挂起/唤醒落在四个点上，循环主体、wake pass、drain与虚拟时钟推进逻辑原样保留：

1. 启动：登记端口（钉住代次），消息不入队。
2. `await`处先拉取已发布的完成——完成早于挂起时直接通过，不留挂起。
3. wake pass前刷新挂起中的外部端口——仍由原有wake pass判定就绪并恢复链。
4. “无可运行链”分支的最前面：存在外部挂起且main未结束时，在注册表条件变量上阻塞，醒来后`continue`；**先于**虚拟时钟推进，所以外部等待不移动虚拟时间。

| 场景 | 观测 |
|---|---|
| 完成早于挂起 | 不丢；`blocks=0`，恢复1次 |
| 挂起后完成 | 恢复恰好1次；重复投递判`DropLate`；由信号唤醒，超时唤醒0次 |
| 空闲700ms | 仅2–3次超时唤醒（250ms取消轮询），无忙轮询 |
| provider永不完成 | 由cancel退出；未决端口收尾释放1次 |
| 取消/完成竞争（200轮） | 每轮释放恰好1次、恢复至多1次；终态为Cancelled或Success |
| 会话关闭后迟到 | `DropLate`；未登记端口`UnknownPort`；不恢复、不重复释放 |
| 多作业等待 | 3个完成、3次恢复、3次释放；未await到的完成保留到收尾释放 |
| 轨迹重放 | 同一轨迹重放3次输出一致、零阻塞；缺一条报具名`Infra` |
| 虚拟时钟 | 阻塞前后读数相同（50→50、0→0）；恢复后的定时器照常触发 |

**交错规则（提议写入m2-scheduler，C01落地）**：外部端口是显式的非确定性来源。存在外部挂起且无可运行链时执行器阻塞，虚拟时钟冻结；外部等待期间的到达按发布次序记入轨迹；重放按轨迹顺序喂入，轨迹耗尽而仍有外部挂起是具名错误。定时器与外部等待并存时，外部等待优先（本探针的选择，C01须评审是否改为“有更早定时器时先推进”）。

**给C01的设计输入**：

- `ExecOutcome`与Auto值含`Rc`，不是`Send`：执行器必须留在自己的线程，宿主层不能把执行结果挪线程。“外部线程只发信号”因此是硬约束而不只是偏好。
- 取消目前靠250ms轮询`AtomicBool`，不是事件驱动。完全事件驱动的取消需要一个通知通道（与完成共用条件变量），否则取消延迟上界等于轮询间隔。
- main已结束后的外部挂起不阻塞，沿用现有drain把Pending端口置为Closed——等待方得到“task closed without replying”。C01须决定后台任务的外部等待在main退出后的语义。
- 探针用`ask`/消息值判定外部作业，是测试夹具的替代物；C01的`SchedAwaitExternal`与job函数注解仍按§3.1/§6第5条另行评审。
- 一次性端口的“至多交付一次、恰好释放一次”由`completion_disposition`加“拉取即释放”共同成立；持续订阅的有界队列未在探针范围内。

## 9. C01开工前核对与提案（2026-12-08，待评审）

### 9.1 对§1缺口表的更正

§1把G1记为“`await`只认任务应答端口；调度器没有消费完成端口的opcode”，漏了已交付的一半：**`form=complete_async`已存在**（`docs/specs/ace-migration/m2-host.md:222`、`auto-bindgen/src/rust_import.rs:274`、`m2-build/tests/sdk_pack.rs:51`）。Auto源码直接写`background_double(6)`，像普通调用。

核实后的实际行为（`av-core/src/foreign_exec.rs:1313` `dispatch_completion`）：宿主为每次调用**自己起一个**worker线程跑provider函数，**执行器线程在`result_rx`上阻塞等待**。所以在多链调度里它会让全部链停摆；调度单元里的foreign调用本来就被`emit.rs`的`admit_sched_unit`拒绝，它和任务/定时器不能共存。

缺口应改述为三点，而不是“从零开始”：

| | 已有（`complete_async`） | 缺的 |
|---|---|---|
| 等待方式 | 执行器线程阻塞 | 链挂起，其他链继续跑 |
| 完成来源 | 宿主拥有的worker线程 | provider自己的线程发信号（ROS的executor线程） |
| 载荷 | i32 | Status/Unit（C03加View） |

C01因此定为**对`complete_async`的扩展**，复用其`CompletionPorts`登记/retire路径，不另起一套job机制。

### 9.2 注解样例（Rust provider片段，现行`auto.bindgen.rust-provider/1`语法）

```rust
//! auto-ffi provider ros.cam/0.1 target= profile=

// auto-ffi fn fetch_frame symbol=ros.cam.frame.v1 form=complete_event
//   物理形态：pub unsafe fn fetch_frame(ctx: i64, port: u64, w: i32, h: i32) -> i32
//   返回 0 = 已受理；负数 = 具名拒绝（宿主当场释放端口，await以该status失败）。
//   provider在自己的线程上恰一次调用宿主导出的 ace_port_complete(port, value)。
pub unsafe fn fetch_frame(ctx: i64, port: u64, w: i32, h: i32) -> i32 { /* ... */ }

// auto-ffi fn start_motor symbol=ros.motor.start.v1 form=complete_event ret=unit
//   完成只报“已发生”，无值。
```

Auto侧沿用现有`await`关键字，不新增源码语法（新增的是内部指令）：

```
let f = fetch_frame(640, 480)
let id = await f          // SchedAwaitExternal：链挂起，其他链继续
```

- `form=complete_event`是**新的具名形态**，不放宽F0域：`ctx`与`port`由宿主注入，用户可见参数只有i32/bool（C03加一个`ForeignView`参数），返回必须是`i32`状态。域外形状照旧具名拒绝`rust-import.*`。
- C01只做`ret=i32|unit`。`ret=view`与视图参数留C03；持续订阅（有界队列）留C02。
- 端口载荷从`I32 | Status`扩为`I32 | Status | Unit`，中立合同`ace-foreign-contract`同步；`ace_port_complete`成为宿主导出符号。

### 9.3 待定的两条规则（建议）

**外部等待与定时器并存。** 建议采用探针的行为：存在外部挂起且无可运行链时执行器阻塞，虚拟时钟冻结；定时器只在虚拟时间到期时触发，而虚拟时钟只在没有外部挂起时推进。理由是确定性——外部事件不改变任何不依赖它的程序的时间读数，重放时轨迹足以复现。代价是一个边上的链在等外部时，另一个链的`sleep`不会“顺路”到期；传感器驱动的循环里这恰是想要的语义。外部等待的超时由provider给（例如ROS等待时自己报`Status(timeout)`），不让虚拟时钟替它计时。备选“更早的定时器先推进”被否：一次真实的外部等待会让后面所有`sleep`立即到期。

**main退出时仍有后台任务在等外部端口。** 建议沿用现有drain：不为其阻塞，Pending端口置Closed，等待方得到既有的“task closed without replying”，之后到达的完成按`DropLate`丢弃。理由是与普通`ask`在main退出时的行为一致，且关闭一定能退出（r8验收项）。备选“等后台任务收尾”会引入无上界的关闭时间。

### 9.4 C01写入范围建议

1. 合同：`PortValue::Unit`、`ace_port_complete`、`completion_disposition`不变。
2. bindgen：`form=complete_event`（新具名域）与物理形态校验。
3. 编译器：`MirInstr::SchedAwaitExternal`、`mir_verify`/`ownership`校验、ABC opcode（`0x4C-0x53`空闲区）。
4. AV：把探针验证过的四个点转为产品代码并删除`c01a-probe` feature；取消改为与完成共用一个通知通道，去掉250ms轮询。
5. native/A2R：`mn_sched_await_external`与`sched_rt`对应项；`admit_sched_unit`有针对性放行`complete_event`调用。
6. 轨迹：执行轨迹记录端口事件次序，宿主可按轨迹重放。

需用户决定的一点：第5项（native/A2R）与AV同一步交付，还是AV先行、native/A2R作为紧随其后的独立一步分别复审。设计原则4要求三lane一致或在设计中具名差异；分两步则AV落地期间须在规范里具名写明“仅AV”。

### 9.5 用户裁定（2026-12-08）

**AV先行，然后做A2R。** native AC未被裁定：C01不在native上声称外部事件等待，登记为具名缺口（`docs/plans/KNOWN-DEBT-AND-RISKS.md`候选），规范在AV落地期间具名写明“仅AV”。§9.3的两条规则用户未提异议，按建议实施：外部挂起时虚拟时钟冻结、超时由provider给出；main退出时沿用drain，Pending端口置Closed。

C01据此拆为两步，各自独立复审：

| 步 | 内容 |
|---|---|
| C01-AV | 合同（`PortValue::Unit`、`ace_port_complete`）、`form=complete_event`、`MirInstr::SchedAwaitExternal`与校验/ABC、AV执行器（探针四点转产品，取消共用通知通道）、轨迹记录与重放、AV用例正负控 |
| C01-A2R | 同一源码在A2R lane等价；`a2x-rust`降级与`sched_rt`；取消后迟到完成被丢等负控 |

## 10. C01-AV实施记录与对§3.1的偏差（2026-12-08）

### 10.1 偏差：不新增opcode与MIR指令，复用“端口＋`await`”

§3.1提议新增`__sched_await_port`内在函数、`MirInstr::SchedAwaitExternal`、`SchedPark::AwaitExternal`与一个ABC opcode。实施时核对现状后改为**复用既有的端口与`await`**，理由：

- `await X`对任意表达式脱糖为`__sched_await(X)`，类型检查只要求`X`是`Deferred`；`.ask(m)`的结果正是`Deferred`。外部作业的调用结果同样是`Deferred`，`await`不需要新语法、新内在函数或新MIR指令。
- 探针（§8）与片1的实测都表明挂起/唤醒只落在四个点上，且这四点都作用在端口状态上，与端口由谁生产无关。给端口加一个“外部”标记比加一种park更小。
- §3.1写的ABC空闲区`0x4C-0x53`**并不空闲**（`abc.rs`：0x4C–0x4F、0x50–0x53、0x54–0x59均已分配）。不新增opcode意味着wire不变，A2R lane不需要同步新增指令。
- §3.1称`emit.rs`的`admit_sched_unit`拒绝调度单元携带foreign调用——那是native lane的行为。**AV调度lane本来就允许两者共存**（`execute_foreign`把含调度指令的模块连同桩表一起交给`execute_sched_with_providers`）。

代价：`SchedAwait`从此承担两种端口的等待，规范里要把“外部端口”写成端口的一种而不是一种新的挂起类别；native/A2R lane若日后接入，复用同一模型。该偏差未改变§9.5裁定的交付顺序，也不改变合同（§3.1的端口载荷扩展、`ace_port_complete`、`completion_disposition`不变）。**此偏差尚待用户知悉**；若要求保留独立opcode，片1的执行器逻辑可以原样搬到新指令的执行臂里，注册表与合同部分不受影响。

### 10.2 片1（分支提交890e3b78ca）

| 层 | 改动 |
|---|---|
| 合同 | `PortValue::Unit`；`PORT_FORMAT`升到`completion-port/2` |
| 注册表`CompletionPorts` | `register_event`/`take_event`（发布后保留到消费者取走）；条件变量`wait_events`/`wake`；`set_event_replay`；已消费端口留**有界**墓碑（4096条）使重复投递判`DropLate` |
| 桩表 | `ForeignCallable::Event{start}`、其准入形状（`(i32…) -> i32`，至多4个标量）、`start_event`（登记→把端口id交给provider→立即返回） |
| AV调度循环 | `SchedTables.ext/ext_awaiting/completion`；`ForeignCall`的Event臂把端口id写入结果槽；`SchedAwait`先拉取已发布的完成；wake pass前刷新；无可运行链时在注册表上等待（虚拟时钟冻结）；drain把未决外部端口置为具名失败；收尾释放 |

**片1实测中纠正的两处自身缺陷**：（1）第一版`wake()`只是让等待重新计时，取消仍要等满轮询间隔——现在“被唤醒且无所发布”立即返回，由调用方重查状态；（2）我一度把`cancel`改成直接删条目，破坏了既有“迟到完成判`DropLate`”的语义（2个存量用例变红），已恢复墓碑。

**片1的证据**（`cargo test -p ace-av --test p1007_event_ports`，9例全绿、5轮稳定）：挂起后完成由信号唤醒（发布后150ms内恢复，远小于250ms的轮询间隔）；完成早于挂起被保留；启动被拒（负status）→`await`以该status失败、端口释放一次；携带status的完成→`await`失败；经`wake`的取消150ms内退出；未经`wake`的取消在兜底间隔内退出；运行结束后迟到`DropLate`、未知端口`UnknownPort`；按记录次序重放结果一致；重放耗尽是具名`Infra`。默认构建：`ace-av-core`库测试115通过/0失败，调度用例19通过，`ace-foreign-contract`全通过，警告数与基线相同（3条存量）。

**片1的边界**：用例把`ask`降级出的指令替换成`ForeignCall`后才执行，**没有**经过源码层的类型检查——`let f = fetch(1)`目前在源码里类型是`int`，`await f`会被resolve拒绝。源码级可用要等片2。`ret=unit`只在合同与注册表层支持。

### 10.3 片2与片3（未做）

片2要让源码直接写通：已准入manifest目前**不携带**完成种类（`RustCompletion`只在bindgen的导入计划里，resolve看不到），所以需要manifest加字段、bindgen识别`form=complete_event`、shim按`(ctx, port, args…) -> i32`转发、resolve把事件调用的结果类型定为`Deferred`。片3：源码级正负控、`ret=unit`、规范沉淀、固定组`ace-av`在冻结提交上重跑、独立复审。

注解样例里的`symbol=ros.cam.frame.v1`是逻辑符号；桩表与物理导出名必须是C标识符，片2须核对bindgen对两者的映射。

### 10.4 片2进展（2026-12-08，分支提交85e1fe392f、cf4c7aeb28）

**又一处此前未知的现状**：调度源码与foreign源码是两个互不相通的编译入口——`compile_scheduler_source`不接受foreign环境，`compile_language_source_with_foreign`走不带调度脱糖的Auto profile。此前没有任何公开入口能编译“带task且调用foreign函数”的程序。§9.4的写入范围清单漏了这一项。

已做：

| 步 | 改动 | 提交 |
|---|---|---|
| 2a | `FnFact.completion: Option<Completion{Sync,Async,Event}>`（serde默认None、None不序列化，既有manifest字节与摘要不变——合同一致性用例56个全过）；29处既有构造点补`completion: None`；`SourceDecl::is_event`；`source_sig`把事件调用的结果定为`Deferred(()->结果类型)` | 85e1fe392f |
| 2b | 合并入口`compile_scheduler_source_with_foreign`（core `adapter.rs`：Scheduler profile带provider时先做调度脱糖；`resolve_with_sched_foreign_source`） | cf4c7aeb28 |

**源码层已在AV上端到端可用**：`let f = p1007_fetch(1001)` / `let v = await f` 直接从源码编译、降级、校验、准入并执行，provider在另一线程完成端口，链挂起后被唤醒（`cargo test -p ace-av --test p1007_event_ports`，11例全绿、3轮一致）。负控成立：事件结果不`await`当值用→编译拒绝；对普通i32的foreign结果`await`→仍被拒绝。

回归：`ace-core` 1327通过、`ace-source-query` 186、`ace-foreign-contract` 59、`ace-av-core` 184、调度用例19，均0失败；`ace-core`警告与基线逐条相同（26条）；`adapter.rs`的格式漂移行数与基线相同（523）。

**未做**：bindgen识别`form=complete_event`与生成shim（真实DLL provider路径）、`foreign_source`/`m2-build`接线、`ret=unit`、只读签名变体与`verify.rs`对Deferred结果的事后核对（现有校验未因Deferred而拒绝，但未加专门规则）、`source_sig_readonly`对事件声明的处理、固定组、独立review。片2b的合并入口只覆盖“Scheduler profile＋显式provider”这一种组合，未评估source-query路径。

### 10.5 片2c与独立复审后的处理（2026-12-08）

**片2c**（`4638abe79d`、`a09ff7119d`）：bindgen识别`form=complete_event`（宿主通道`ctx: i64, port: u64`只允许作为前两个参数、不计入4参上限、对源码不可见；域外形状具名拒绝）；启动shim为`fn(ctx, port, args: *const i32, argc: u8) -> i32`（argc不符返回-1，panic返回1）；加载器把Event导出绑成`ForeignCallable::Event`。真实管线用例（注解→bindgen→生成shim→rustc cdylib→加载→AV调度）2例通过。注解`symbol=`须为带点逻辑符号，bindgen导出物理名——§10.3的疑问就此关闭。

**启动status约定**：0＝已受理；负数＝具名拒绝；**正数保留给“启动失败”**（生成shim把panic报告为1）。片1只把负数当拒绝，正数会被当作已受理而端口永不完成；`ef5ad35e6b`修正。

**独立复审**（只读，范围`e18087b61c..a09ff7119d`）：yes-with-follow-ups，12项发现。无丢唤醒、无自旋、恰好释放一次、探针无残留等经阅读核实。处理（`71faf1b63b`）：

| 发现 | 处理 |
|---|---|
| F1 drain语义偏离了用户接受的规则 | **改回按规则**：main退出后未决的外部端口与未应答的ask同样置`Closed`，等待方得到既有的“task closed without replying”。§10.2表中“drain把未决外部端口置为具名失败”一句作废。用户此前未就此表态；若希望对外部作业用专门消息，属于对该规则的修订，另行记录 |
| F2 只读签名缺事件分支 | `source_sig_readonly`补上同一`Deferred`结果；签名未登记时具名报错 |
| F3 正数status无文档 | `EventStartFn`文档与bindgen报错文案补齐 |
| F5 丢弃具名错误码 | 拒绝时保留`code: message` |
| F6 drain段缩进 | 随F1重写消失；`av.rs`格式漂移由基线728行降到714行 |
| F7 drain后迟到完成仍判发布 | drain时即释放注册表端口，此后到达为`DropLate` |
| F8 非调度面无用例 | 新增：无调度面的模块调用事件函数得具名`Infra`，作业不启动 |
| F9 被拒启动残留端口id | 只为已受理的作业登记 |
| F12 跨行字符串 | 已修 |
| F4 `ctx`写死0、F10 有守卫的`unreachable!`、F11 `FACTS_FORMAT`未升版 | 未改，记为债务候选 |

新增两例后事件用例14个全绿。回归：`ace-core`1327、`ace-source-query`186、合同59、`ace-av-core`184、bindgen 22、调度20、真实管线2，均0失败。

**环境性失败（未在基线重放）**：`ace-m2-build`的`p1123_*`两例（`prepared.missing`）；`py_project_1107`的三个A2py用例偶发（`python interpreter unavailable`，本机Python解释器发现间歇失败，一次同时打掉三个）。

**固定组`ace-av`在`a09ff7119d`上**：整组未通过——1800秒截止被杀，执行2242/2310；唯一失败是基线存量`wave9b_1278`。未到达的68例用同一配置单独补跑，**68/68通过**。覆盖因此完整（2310个全部有终态），但组作为门禁仍是红的：截止超时与存量失败均不属于本步，本步未修。

**待merge时沉淀的规范行**：`m2-host.md:34`与`:222`、`auto-bindgen/project.md:20-25`、`m2-scheduler.md:36-38`、`av-rust-provider-coverage.md:124`。

### 10.6 用户裁定（2026-12-08）与`ret=unit`的卡点

**裁定**：（1）drain维持现有语义——main退出时未决外部端口与无人应答的ask同样置`Closed`，等待方收到“task closed without replying”，迟到完成记为`DropLate`；结案。（2）固定组允许本阶段一次性例外：代码冻结后，在同一提交、同一测试配置下补跑未到达的用例；适用用例全部有终态且唯一失败仍可归因为基线存量`wave9b_1278`，即接受本阶段的验证证据。`cargo t ace-av`仍如实记红，超时与存量失败单独跟踪；出现新增失败则先查明再放行。（3）`ret=unit`按原范围补齐；宿主导出`ace_port_complete`仍归C02。顺序：补齐`ret=unit`→在冻结提交上收齐证据并独立复审→标记C01-AV已复审→C01-A2R。

**`ret=unit`已做到MIR边界**（`3fac52bf74`）：

| 层 | 状态 |
|---|---|
| 合同 | `Completion::EventUnit`；`is_event()`覆盖两种，`is_event_unit()`区分 |
| 定型 | 事件条目的资源`ret`是**启动status通道**（i32），不是`await`到的值；`await`到的值由完成种类决定：`Event`→i32，`EventUnit`→unit |
| bindgen | `form=complete_event ret=unit`，provider写`-> ()`；仅在带宿主通道时放行`()`返回；shim对unit作业固定返回0（已启动） |
| 加载器 | `EventUnit`导出绑成`ForeignCallable::Event` |
| 执行器 | `PortValue::Unit`→`Published(Value::Unit)`（片1已有） |

bindgen 24例（新增2例）通过；回归全绿。

**卡点：源码写不出unit的`await`。** 两层原因，都不是疏漏而是既有设计：

1. 源码语法没有“`await`作语句”的形式。`await`只能出现在表达式里；调度面走CST语法项目，表达式语句的起始token只允许ident/true/false/int。`let v = await f`能过语法，但——
2. 类型化MIR禁止unit占槽（PLAN-862 `mir.unit-placement`：“unit是零宽的，只能是入口返回操作数”），而`SchedAwait`必然带结果槽。

所以需要**一个不带结果槽的await指令**，wire上加一个opcode（`0x5A`起可用）。这与§10.1“不新增opcode”的简化相抵：i32载荷不需要新指令，unit载荷需要。**这是设计选择，未擅自实施**：

- 方案A：新增`MirInstr::SchedAwaitUnit`（无dst）＋opcode；改动面为`mir.rs`、`ownership.rs`、`mir_verify`、`abc.rs`编解码、`instr_spec`助记符、`av.rs`执行臂与`is_scheduler_instruction`、降级分支，以及两套解析器（CST与手写）放行await语句；A2R/native日后再接。
- 方案B：放宽`mir.unit-placement`，允许零宽临时槽。改动小，但动了PLAN-862的不变量（“其余槽不得为unit——那会是一个unit类型的值”）。
- 方案C：`ret=unit`不在C01交付，登记为具名缺口。此时`EventUnit`在合同/bindgen/定型/加载器层成立，只是源码层不可达。

未采纳的做法：把unit在类型层伪装成i32（类型不诚实）。

### 10.7 `ret=unit`结案：`f.wait`语句复用`SchedAwait`（2026-12-08）

**用户裁定**：先走更小的路径——用`f.wait`语句完成`ret=unit`，复用现有`SchedAwait`与closures profile的零宽临时槽；源码与PLAN-1299对齐（等待统一写`.wait`）。方案A（无结果槽指令）只作这条路径走不通时的后备。同时**保留unit作业的启动拒绝通道**：Rust provider继续返回`i32`启动状态，`ret=unit`只声明等待到的类型。

**结果：复用路径成立，§10.6的卡点消失，A/B/C均未采纳，无新增opcode、无新增MIR指令、`mir.unit-placement`不变。**

| 层 | 实际情况 |
|---|---|
| 源码 | `f.wait`作语句由PLAN-1299引入：`sched_desugar`把它改写为`__sched_await(f)`，CST项目接受它作表达式语句 |
| 定型 | `EventUnit`给出`Deferred(()->Unit)`，`.wait`从`Deferred`取结果类型＝unit |
| MIR | 降级为现有`SchedAwait`，结果槽是`SlotKind::Temp`；PLAN-862禁止的是**具名**unit槽，PLAN-964已允许closures profile的零宽临时槽——正是本路径 |
| ABC | 现有opcode，编解码无改动 |
| AV | `PortValue::Unit`→`Value::Unit`，恢复一次；启动状态非0时`.wait`处给出具名错误 |

**对§10.6表格的一处更正**：bindgen不再接受provider写`-> ()`。provider的返回**一律**是启动状态（`-> i32`），`ret=unit`只声明等待到的类型；`()`返回的函数按签名域拒绝（`rust-import.domain`）。理由：把正常返回统一映射成0会丢掉具名的启动拒绝。

**验收**（源码级`ace-av --test p1007_event_ports` 17例，真实管线`ace-abi` `p1007_event_provider` 4例）：

- `let f = p1007_start(1001)`＋`f.wait`：`Unit`完成后恰好恢复一次，端口释放一次，第二次完成是`DropLate`，唤醒走信号（<150ms）。
- 启动拒绝（-7）与启动失败（1）：`.wait`处分别得到“status -7”与“failed to start”，等待之后的代码不执行，端口释放一次。真实管线同样覆盖拒绝（`begin(-5)`→“status -5”）与接受后停驻。
- 负控：绑定unit等待的值、把unit等待当值打印，均被拒。

**依赖与顺序**：`.wait`语法在PLAN-1299分支（已复审，T-07待合并）。为跑通真管线，`plan-1299-dev`已并入`plan-1007-dev`（`7ae9dd0e51`，无冲突）；因此**PLAN-1299须先于PLAN-1007的C01落地**。

**债务候选**：`let f = <事件调用>`之后不等待并不报错（i32事件与unit事件相同），该future由drain关闭。这是既有行为，1299的“不得丢弃未等待future”规则只管裸调用语句，不管绑定后的局部量；不在本阶段收紧。

### 10.8 C01-AV冻结提交上的固定组与独立复审（2026-12-08）

**冻结提交**`c031c21cf8`（其后仅两个不改语义的提交：`79f3f0783a`把`av.rs`事件臂按rustfmt排版，`av.rs`漂移回到与基线相同的50段；代次安全用例一个）。

| 固定组 | 结果 |
|---|---|
| `ace-foreign-contract`、`auto-bindgen` | 通过 |
| `ace-abi` | 405/407；2例缺`ace_std_sqlite.dll`（合并带进来的新provider未被准备步骤构建），补建后2/2通过 |
| `ace-source` | 1326/1327；`p116_bool_properties_emit_the_boolean_branch_shape`失败 |
| `ace-av` | 1800秒截止，到达2358/2425；未到达67例在同一提交、同一配置下补跑，全部到达并通过 |

**失败逐项定性**（适用用例全部有终态）：

| 用例 | 定性 | 依据 |
|---|---|---|
| `wave9b_1278` | 基线存量 | 此前各轮同一例同一原因 |
| `wave9c_1279`、`stdlib_autodown_1291_ffi_parity_coverage`、`p116_bool…` | **基线存量**（合并新master后带进来的） | 在去掉1007改动的基线`7c934ddd17`上以完全相同的方式失败（`i64: A2xCollElem`未满足；avc模块21≠20；每分支压入0≠2） |
| `crypto_1229`、`crypto_x509_1245`、`error_testing_1237`、`sys973_v03`、`v02_d06`、`wave9a_1276` | 机器负载（时间预算） | 首跑与大量HTTP重用例并行时超预算；单独或补跑时通过（`crypto_1229`单独8.4s，预算10s） |
| `sqlite_1301`×3、abi 2例 | 准备缺口 | 缺provider DLL，补建后通过 |

**没有由C01-AV引入的失败。** `cargo t ace-av`如实记红：截止超时＋5个基线存量失败。**这与批准口径的字面有出入**：口径写的是“唯一失败可归因于`wave9b_1278`”，现在基线存量是5个（另外4个来自合并进来的新master与1299，不是本计划改动）。按“新增失败先查明”的要求已逐个在基线上回放，提请用户知悉并确认按此口径接受。

**独立复审**（范围`7c934ddd17..79f3f0783a`及其后的测试提交）：

- 验收逐条：语言级等待（i32、unit）✔；非I32载荷（`Unit`）✔；取消（经唤醒、未经唤醒）✔；迟到完成`DropLate`✔；重放2例✔；drain✔；**代次安全**——复审时发现没有用例直接覆盖，已补`a_previous_generation_cannot_complete_the_next_run`（两次运行端口id故意相同，旧代次完成判`DropLate`，新运行不被唤醒）。
- 健康：改动文件零新增编译警告（`ace-foreign-contract`的未用导入等4条为基线自带）；无调试打印、无冲突标记；格式漂移逐文件与基线相同（`fmt_drift.sh`）。
- 遗漏/延后：无未批准延后。workaround：无。`rust_import.rs`一处`unreachable!("filtered above")`经核对确属不可达（上方两行已过滤）。
- 债务候选：D-1007-06（未等待的事件future不报错）、D-1007-07（真实管线上`Unit`完成后恢复一次未覆盖，归C02）、D-1007-08（固定组准备步骤不构建`ace-sqlite-provider`，`sqlite_1301`与abi 2例在冻结配置下必然先红）、D-1007-09（`ace-av`在负载下撞1800秒截止，HTTP重用例饥饿）。

### 10.9 C01-A2R实施与独立复审（2026-12-08）

**实现**（分支提交`5daf0c59f9`，基面`22de3b29de`）：遵循§10.1“复用端口＋`.wait`”的AV模型，在`ace-a2x-rust`上补齐与C01-AV等价的外部事件端口支持，无需新增opcode或修改`a2x-core`：

| 层 | 改动 |
|---|---|
| `a2x-rust/src/foreign_bridge.rs` | 为`decl.is_event()`（1–4个`I32`入参、`Pure { ret: I32 }`启动状态）生成`extern "C" { fn <symbol>(ctx: i64, port: u64, args: *const i32, argc: u8) -> i32; }`与`a2x_foreign_<name>`包装，经`a2x_sched_event_start(..., decl.is_event_unit())`接入调度运行时；域外签名仍具名拒`a2r.foreign-unsupported` |
| `a2x-rust/src/sched_rt.txt` | 新增`A2xEventDisposition`（`Publish`/`DropLate`/`UnknownPort`）、代次标记`u64`端口id（`(generation << 32) | seq`）、4096条有界墓碑、`a2x_sched_event_start`（锁外调用start防同步完成死锁；拒绝/启动失败/panic入`LangErr`）、`a2x_sched_event_complete_i32`/`status`/`unit`与`ace_a2r_port_complete`、`a2x_sched_cancel_event`、`a2x_sched_reset_for_next_run`；更新`a2x_sched_detach`与`a2x_sched_drain`（设`draining`、关闭未决外部端口释放等待方、记录墓碑、推进`generation`） |
| `a2x-rust/src/lower_coll.rs`、`lower.rs`、`provider.rs` | 非调度模块（`!has_sched_ops()`）调用或携带事件声明时在降级/运行时生成阶段具名拒`a2r.foreign-unsupported`；`lower.rs`调度解包补充`VTy::Unit => "a2x_un_unit"` |

**验证**（提交`5daf0c59f9`；因`PLAN-1299`正在主检出组运行`cargo-nextest`，本轮定向测试均以`-j 2`执行）：

| 命令 | 结果 |
|---|---|
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-a2x-rust --test p1007_event_ports_a2r` | 12通过/0失败（并发task＋延迟完成、`DropLate`/`UnknownPort`、普通语言通道`lang_channel`、同步早完成、`ret=unit`语句`.wait`、拒绝`-7`/启动失败`1`（i32与unit）、status完成失败、取消唤醒与迟到丢弃、后台`go`任务被`drain`关闭不挂起、跨代次安全`gen=1`无法唤醒`gen=2`、非调度面具名拒绝、桥接正反单测） |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-a2x-rust --test a2r_rich_foreign_bridge_1250` | 2通过/0失败 |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-a2x-rust --lib` | 6通过/0失败（既有运行时与字节身份测试无回归） |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance p1007_event` | 7通过/0失败（AV 4例＋A2R经真实`auto-bindgen`＋`rustc cdylib`＋`-l f0_text_provider`链接执行3例：`refuse(8)`→`status -8`、`begin(-5)`→`status -5`、`accept(640)`稳定停驻） |

**独立复审**：

- 验收逐条对照：语言级等待（i32、unit）✔；非I32载荷（`Unit`）✔；取消✔；迟到完成`DropLate`✔；`drain`关闭后台事件✔；代次安全（相同低32位seq、跨代次`DropLate`不唤醒新运行）✔；真实cdylib管线✔。
- 健康：改动现有文件（`foreign_bridge.rs`、`lower_coll.rs`、`lower.rs`、`provider.rs`、`p1007_event_provider.rs`）`rustfmt --check`漂移段数与基线`22de3b29de`逐文件相同（3/6/1/0/0）；新建`p1007_event_ports_a2r.rs`已`rustfmt`且`--check`通过；`ace-a2x-rust --tests`与`ace-abi --test conformance`零新增警告；diff内无调试打印/冲突标记/workaround。
- 至此T-C01（C01-AV＋C01-A2R）两步均已完成并独立复审，native lane仍保持具名缺口。

## 11. T-C03 实施与独立复审（2026-12-08）

**实现**（分支提交`4a8eeaf9e0`，基面`ff5b996c4a`）：落地provider持有、代次受限、引用计数、只读、可跨`.wait`/task保活的大容量缓冲视图（`ForeignView` / `ByteView`）及相关平台原语，覆盖AV与A2R双端（`ace-native`保持诚实具名不支持`ERR_UNSUPPORTED`）。

### 11.1 合同与分层改动

| 层 | 改动 |
|---|---|
| `ace-foreign-contract` | 新增`view.rs`（`VIEW_FORMAT = "autoabi.contract.foreign-view/1"`、`ForeignView`、`ViewReleaseFn`、`ViewResidencyBudget`（默认64 MiB / 256 views）、`ViewReleaseReason`、`ViewEvent`与纯结构校验）；`port.rs`升级`PORT_FORMAT = "autoabi.contract.completion-port/3"`并新增`PortValue::View(u64)`；`facts.rs`与`manual.rs`新增`Completion::EventView`与`SourceDecl::is_event_view()` |
| `auto-bindgen` / `ace-core` | `rust_import.rs`识别`form=complete_event ret=view`生成`RustCompletion::EventView`；`foreign_resources.rs`将`EventView`定型为延迟等待句柄；`source/platform_io.rs`、`source/resolve.rs`为`SourceProfile::Scheduler`按`CAP_VIEW = "platform.view"`准入8个只读视图原语（`view_len`、`view_at`、`view_slice`、`view_share`、`view_materialize`、`view_buf_at`、`view_buf_free`、`view_close`） |
| `ace-av-core` / `ace-av` | `platform_io.rs`与`mir_verify/mod.rs`注册`CATEGORY_VIEW = "platform.view/1"`、`CAP_VIEW`及8个`PlatformOpKind::View*`；`foreign_exec.rs`实现`ForeignViewTable`（代次检验、引用计数、字节/视图驻留预算、显式物化与只读/越界/关闭拒绝）并接入`CompletionPorts`（`DropLate`即时释放）与`ForeignSession`；`av.rs`与`host.rs`放行`auto.platform.view.*`走`ForeignViewTable`派发而不误触发外部`platform` provider闸门；`foreign_source.rs`识别`RustCompletion::EventView` |
| `ace-a2x-rust` / `ace-native` | `sched_rt.txt`新增`A2xForeignView`、`A2xViewTable`、`a2x_sched_event_complete_view`、代次推进清空与8个`a2x_view_*`函数；`rt.rs`补齐`CAP_VIEW`对`sched_rt.txt`的覆盖校验；`native/src/platform_io.rs`为`ViewLen..ViewClose`补充`shim_symbol_for`、`is_sys973_kind`与`SYS973_KINDS`具名不支持桩 |

### 11.2 释放恰好一次（Release-Exactly-Once）生命周期矩阵

核对`ForeignViewTable`与`A2xViewTable`全部6条生命周期路径，`release(owner_token)`均在**退出内部`Mutex`锁之后**通过`owner.released`幂等守卫触发且仅触发一次：

| 路径 | 触发点 | 结果 |
|---|---|---|
| 1. 正常关闭 | 最后一个持有句柄`view_close(v)` | `refcount` 1→0，`released=true`，释放锁后调用`release` 1次 |
| 2. 切片＋跨task共享 | `view_slice`/`view_share`递增`refcount`；先关原句柄保留`refcount=1`，最后持有者关闭 | 前次关闭`release=0`，最后持有者关闭时调用`release` 1次 |
| 3. 取消／迟到端口完成 | `CompletionPorts::complete`/`ace_a2r_port_complete`命中`DropLate`并带`PortValue::View` | 立即按`LateOrCancelled`关闭视图并调用`release` 1次 |
| 4. 会话退出／代次推进 | `teardown` / `bump_generation` / `a2x_sched_drain`调用`release_all_owners_locked`或`a2x_view_advance_generation` | 回收全部未释放owner，设`released=true`并清理物化缓冲，锁外逐个调用`release` 1次 |
| 5. 显式物化后关闭视图 | `view_materialize(v)`拷贝到独立宿主缓冲，随后`view_close(v)` | `view_close(v)`立即调用`release` 1次；物化缓冲继续可读直至`view_buf_free`或teardown |
| 6. 注册／预算拒绝 | 过期代次、超出`max_bytes`或`max_live_views` | `register`不插入表项，退出锁后直接调用`release(desc.owner)` 1次 |

### 11.3 定向验证（终稿格式化后提交`4a8eeaf9e0`重跑全绿）

| 命令 | 结果 |
|---|---|
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-av --test p1007_foreign_views` | 7通过/0失败（4 MiB跨`.wait`零拷贝且`run_bytes()==0`、跨task `view_slice`+`view_share`引用计数、`view_materialize`单次计数且晚于`view_close`可读、`DropLate`释放、teardown释放未闭句柄、字节/视图数预算拒绝、已关闭/越界/过期代次/只写写拒绝负控） |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-a2x-rust --test p1007_foreign_views_a2r` | 3通过/0失败（4 MiB零拷贝跨`.wait`与`view_slice`/`view_share`/`view_materialize`、取消+迟到`DropLate`与`drain`清理释放1次、过期代次/越界/已关闭负控） |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-av --test p1007_event_ports` | 18通过/0失败 |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-a2x-rust --test p1007_event_ports_a2r` | 12通过/0失败 |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-foreign-contract` | 58 lib＋3 conformance通过/0失败 |
| `cargo test -j 2 --manifest-path Cargo.toml -p auto-bindgen` | 25通过/0失败 |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance p1007_event` | 7通过/0失败 |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-av-core --lib` | 115通过/0失败 |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-a2x-rust --lib` | 6通过/0失败 |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-native --lib -- --skip linux_lang` | 34通过/0失败（8个`linux_lang`按2026-11-14 Windows排除Linux裁定跳过；未跳过时仅`scheduler_task_routes_to_sched_arm_instead_of_native_unsupported`因含pre-1299 `await`语法报错） |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-core --lib` | 156通过/0失败/1 ignored |

### 11.4 独立复审

- 格式健康：全部新建`.rs`文件（`foreign-contract/src/view.rs`、`av/tests/p1007_foreign_views.rs`、`a2x-rust/tests/p1007_foreign_views_a2r.rs`）经`rustfmt`后`--check`为0漂移；全部修改文件（`av.rs` 50、`host.rs` 3、`av-core/platform_io.rs` 56、`foreign_exec.rs` 0、`foreign-contract/lib.rs` 0、`rust_import.rs` 0、`rt.rs` 0、`foreign_resources.rs` 0、`core/platform_io.rs` 0、`foreign_source.rs` 27、`native/platform_io.rs` 6）保持或低于基线`ff5b996c4a`漂移数，已修复`resolve.rs:28218`及`host.rs:334`/`av.rs:810`/`platform_io.rs:10552`引入的4处格式漂移并在修复后重跑全部11项测试通过。
- 编译与代码健康：移除`OwnerBacking::generation`未使用字段警告后，所有改动文件与新增测试零新增编译警告；`git diff ff5b996c4a`扫描无调试打印、无冲突标记、无临时workaround；6条生命周期路径全部锁外释放且只触发一次。
- 下一步按r8顺序进`T-C02`（真实provider线程通过`ace_port_complete`与有界订阅队列异步发布完成）。

## 12. T-C02 实施与独立复审（2026-12-08）

**实现**（分支提交`9819a78c77`，基面`a9eebef192`）：打通真实provider OS线程通过`AceEventHostCtx` / `ace_port_complete*`与有界订阅队列异步完成端口，同时保持既有同步跨线程回调桥具名拒绝（`i64::MIN`）不变。关闭`D-1007-07`（真实cdylib管线上`Unit`完成后恢复一次）与C01复审遗留项`F4`（`ctx`不再写死`0`）。

### 12.1 ABI与分层改动

| 层 | 改动 |
|---|---|
| `ace-foreign-contract` | `view.rs`新增`ViewReleaseReason::DroppedOverflow`；新增`event_host.rs`并在`lib.rs`导出：`AceEventHostCtx`（`#[repr(C)]`，`EVENT_HOST_MAGIC = 0x4143_4545_5654_0001`、`EVENT_HOST_VERSION = 1`、`host_id`与7个函数指针）、`SubOverflowPolicy`（`DropOldest`/`DropNewest`）、`validate_event_host_ctx`（拒绝0、零页、未对齐及错误magic/version）、完成处置码与订阅推入码 |
| `auto-bindgen` | 新增`crates/auto-bindgen/src/event_shim_prelude.rs`，仅在manifest含`Event`/`EventUnit`/`EventView`函数时随`generate_shim`发出（保持非事件F0 shim字节与摘要不变）。提供`ace_port_complete` / `_i32` / `_status` / `_unit` / `_view`及`ace_sub_open` / `_push_i32` / `_push_view` / `_recv_bind` / `_close`无链接符号依赖封装，对无效`ctx`调用`*_view`时先释放`owner` 1次再返回`-1` |
| `ace-av-core` | `foreign_exec.rs`新增`EventSubTable`（有界`VecDeque`、`DropOldest`/`DropNewest`、非嵌套锁、锁外调用`release`与`ports`/`views`）、`AV_EVENT_HOSTS`进程固定注册表与7个`catch_unwind`回调、导出`#[no_mangle] pub extern "C" fn ace_port_complete`；接入`ForeignStubTable::{new, start_event, bump_generation, Drop}`，传真实`event_host_ctx`给`start(...)`。同时修复`PortRegistryInner::complete`：事件端口在发布后尚未被`take_event`消费前再次完成现按`cancelled = open.released || (event && published.contains_key(&port))`直接判`DropLate`而不覆盖原完成 |
| `ace-a2x-rust` | `sched_rt.txt`新增同构`A2xEventHostCtx`、静态`A2X_EVENT_HOST_CTX`、`A2xSubTable`及7个回调；`a2x_sched_event_start`改为传入`A2X_EVENT_HOST_CTX`指针；`a2x_sched_drain`在`a2x_view_advance_generation`前先执行`a2x_sub_close_all()`；导出`ace_port_complete`并保留`ace_a2r_port_complete` |

### 12.2 有界订阅队列与释放矩阵

全部订阅生命周期与异步视图完成路径均在退出内部`Mutex`后触发`release(owner)`且仅释放一次：

| 场景 | 行为与释放 |
|---|---|
| `DropOldest`满队推入视图 | 驱逐队首旧视图并计数`dropped_count += 1`，释放锁后通过`ViewReleaseReason::DroppedOverflow`释放被驱逐视图1次 |
| `DropNewest`满队推入视图 | 拒绝新视图、保持队内已有帧、释放锁后直接调用新视图`release(owner)` 1次，返回`SUB_PUSH_DROPPED_NEWEST` |
| 等待端口取消后推入竞态 | 若`waiter_port`已取消，`CompletionPorts::complete` / `complete_event_port`判`DropLate`并即时关闭视图释放1次，返回`SUB_PUSH_DROPPED_CANCELLED` |
| 会话结束 / `bump_generation` / `sub_close` | 唤醒挂起等待方以错误状态`-2`退出不挂起，排空队列并按`SessionTeardown`释放所有缓存视图1次；之后到达的`ace_port_complete*`/`sub_push_view`返回`DISPOSITION_DROP_LATE`/`SUB_PUSH_CLOSED`且释放传入视图1次、零UAF |
| 无效/篡改`ctx` | `validate_event_host_ctx`返回`None`，返回`DISPOSITION_INVALID_CTX`（`-1`）并在`*_view`封装内释放传入视图1次 |

### 12.3 定向验证（终稿`9819a78c77`重跑11项全绿）

| 命令 | 结果 |
|---|---|
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-foreign-contract` | 59 lib＋3 conformance通过/0失败（含`event_host_ctx_layout_and_validation`） |
| `cargo test -j 2 --manifest-path Cargo.toml -p auto-bindgen` | 26通过/0失败（含`event_shim_prelude_emits_only_for_event_manifests`） |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-av --test p1007_event_provider_threads` | 5通过/0失败（跨线程同步回调仍返回`i64::MIN`且0次进入Auto、`ForeignStubTable` Drop后迟到释放1次、`DropOldest`/`DropNewest`/取消竞态/`bump_generation`、空与篡改`ctx`负控） |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance p1007_event` | 14通过/0失败（既有7例＋新增5 AV＋2 A2R真实OS线程cdylib用例：线程`i32`唤醒、`Unit`唤醒＋重复完成判`DropLate`、4 MiB零拷贝视图经线程投递与1次释放、AV `DropOldest`/`DropNewest`、多task并发唤醒、A2R线程`i32`+`Unit`+4 MiB视图、A2R `DropOldest`订阅流） |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-av --test p1007_foreign_views` | 7通过/0失败 |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-a2x-rust --test p1007_foreign_views_a2r` | 3通过/0失败 |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-av --test p1007_event_ports` | 18通过/0失败 |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-a2x-rust --test p1007_event_ports_a2r` | 12通过/0失败 |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-av-core --lib` | 115通过/0失败 |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-a2x-rust --lib` | 6通过/0失败 |
| `cargo test -j 2 --manifest-path experimental/ace/Cargo.toml -p ace-native --lib -- --skip linux_lang` | 34通过/0失败/8 filtered out（`linux_lang`按2026-11-14 Windows排除Linux裁定跳过） |

### 12.4 独立复审

- 格式健康：全部8个改动与新增`.rs`文件（`rust_import.rs`、`event_shim_prelude.rs`、`event_host.rs`、`view.rs`、`lib.rs`、`foreign_exec.rs`、`p1007_event_provider.rs`、`p1007_event_provider_threads.rs`）`rustfmt --check`均为0 diffs；终稿修改后全部11项测试套件重跑全绿。
- 锁序与安全健康：复审期间在`EventSubTable::push_view`预检分支捕获1处持有`MutexGuard`时早退调用`release`的隐患，已改为退出作用域锁后释放（移除原`release_and_return`）；全部改动文件与测试零新增编译警告，diff无调试打印或workaround，真实OS线程在cdylib卸载前均通过`p1007_async_join_all`合流。
- 下一步按r8顺序进`T-C04`（Linux `dlopen` provider装载、facade `cfg`放宽、`ac-build` Linux产物与Aunix VM验证）。

## 13. T-C04 实施与独立复审（2026-12-08）

**实现**（分支提交`fe57584519`，基面`7096987ae7`）：打通Linux glibc（`x86_64-unknown-linux-gnu`）上的provider ELF64 `cdylib`构建与检查、`dlopen(RTLD_NOW | RTLD_LOCAL)`加载、`auto-lang-ace-host`宿主门面生命周期以及`ace-m2-build` SDK打包/迁移执行，并在WSL `Ubuntu-22.04`与Aunix NixOS VM（Linux 6.18.57 / glibc 2.42 + `nix-ld`）实机验通无ROS依赖的`.so` provider与`AceEventHostCtx`＋`ForeignView`。

### 13.1 跨层改动与Linux构建关键发现

| 层 | 改动 |
|---|---|
| `ace-foreign-contract` / `auto-bindgen` | `plan.rs`新增`LINUX_TARGET = "x86_64-unknown-linux-gnu"`与`LINUX_CALLCONV = "sysv64"`；`ManualManifest::validate()`放行`(LINUX_TARGET, "sysv64")`并继续拒绝交叉错配与`musl`/`aarch64`；`to_manual_manifest_for_target`按`expected_target`映射`(target, callconv)`（Windows保持字节不变） |
| `ace-abi` | `lib.rs`移除顶层`#![cfg(windows)]`，将Windows专用模块维持`#[cfg(windows)]`、向`#[cfg(any(windows, target_os = "linux"))]`开放`rust_provider`与`provider_build_cache`（Windows专用bin工具加`#[cfg(windows)]`守卫，C/Python/SQLite/AVC帮助函数维持`#[cfg(windows)]`）。新增跨平台`inspect_rust_elf_cdylib`（提取ELF64小端`ET_DYN` `x86_64`动态导出、`DT_NEEDED`、`DT_SONAME`）及Linux glibc `linux_dl`（禁止裸相对名隐式搜索、`dlopen(RTLD_NOW \| RTLD_LOCAL)`/`dlsym`/`dlclose`/`dlerror`；`musl`具名拒绝）。Linux `cdylib`构建追加`-C strip=debuginfo`（Cargo单元于Linux追加`[profile.dev] strip = "debuginfo"`），剥离`libstd` DWARF以与Windows `.pdb`对齐并使`.so`保持在`M2Build` 8 MiB十六进制回执预算内 |
| `ace-core` | `link.rs`以`#[cfg(unix)] mod job`（`CommandExt::process_group(0)`＋`Drop`向`-pgid`发送`SIGKILL`）替代原非Windows空桩，使`run_deadlined_typed`在Linux同样具备子树隔离回收能力，零改动Windows `JobGuard` |
| `auto-lang-ace-host` | 将F0 provider注册表（`build_f0_text_provider` / `register_*` / `revoke` / `readmit` / `teardown`）与`HostExecutor::run_foreign`放宽至Windows＋Linux glibc，并在`run_console_text`接线`LinuxPlatformIo::default()`；`run_sys_script`保持`#[cfg(windows)]`并维持`ace.sys/lane-unavailable`具名拒绝 |
| `ace-m2-build` | 修复`compat.rs` `TargetAxis::host()`在Linux误报`env = "unix"`的缺陷，改为准确发射`"gnu"` / `"musl"`；放开`rust_project`与`driver.rs` Linux glibc编译/打包/执行路径；跨平台抽象`DLL_PATH`（`providers/rust/libprovider.so`）、`open_pinned_read`（`lock_shared`）、`has_reparse_or_symlink`；修复`recipe.rs:168` `write_to_dir`在非Windows对`/`替换`\`造成扁平文件名缺陷 |

### 13.2 跨平台定向验证（终稿格式化后提交`fe57584519`重跑全绿）

| 平台与命令 | 结果 |
|---|---|
| Windows `ace-core --lib` | 156通过/0失败/1 ignored（含`link.rs`全部子树隔离回归） |
| Windows `ace-foreign-contract` | 60通过/0失败（含`linux_target_and_sysv64_callconv_validate_and_reject_mismatches`） |
| Windows `auto-bindgen` | 27通过/0失败（含`linux_target_manifest_uses_linux_target_and_sysv64_callconv`） |
| Windows `ace-abi --lib` | 57通过/0失败（含`elf_inspector_extracts_exports_needed_and_soname`及错架构/`ET_REL`/PE/截断负控） |
| Windows `ace-abi --test conformance p1007_event` | 14通过/0失败（291 filtered out） |
| Windows `ace-m2-build --lib / compat_selection / sdk_pack` | 3/3、5/5、10/10通过/0失败 |
| Windows `auto-lang-ace-host --lib` | 6通过/0失败 |
| WSL Ubuntu-22.04 `ace-foreign-contract` | 60通过/0失败 |
| WSL Ubuntu-22.04 `ace-abi --lib --test p1007_linux_provider` | lib 2/2 ＋ 集成 4/4通过/0失败（`f0_text` ELF构建与AV执行、OS线程`AceEventHostCtx`+64 KiB `ForeignView`零复制及1次释放、wrong-arch AArch64 ELF/损坏字节/裸名/缺符号/代次0负控、预构建`.so`冒烟） |
| WSL Ubuntu-22.04 `ace-m2-build --lib --test p1007_linux_sdk` | lib 3/3 ＋ SDK 1/1通过/0失败（`linux/x86_64/gnu`识别、`build`→`build_sdk`→删dev缓存→迁移`run_sdk`返回`9`） |
| WSL Ubuntu-22.04 `auto-lang-ace-host --lib` | 7通过/0失败（含`linux_host_executor_f0_provider_lifecycle_works`完整build/run/revoke/readmit/teardown生命周期） |
| Aunix NixOS VM (`visus@192.168.29.131`, Linux 6.18.57, glibc 2.42 + `nix-ld`) | 预构建`p1007_linux_provider` + `libevent_view_provider.so`运行`linux_prebuilt_closure_runtime_smoke`＋`linux_provider_negative_controls` 2/2通过/0失败（0.05s，远程暂存清理完成） |

### 13.3 具名记录的Linux缺口与边界（按§4口径）

- **Aunix VM无预装`rustc`/`cargo`/`gcc`**：Aunix NixOS目标通过预构建闭包+`nix-ld`动态加载执行，源码期编译provider（`build_f0`/`build_source`）在开发构建机WSL Ubuntu-22.04验证，不把源码期编译能力误报到精简NixOS运行态。
- **`run_sys_script`保持`#[cfg(windows)]`**：`stdlib_sys_argv_process_source`与`LinuxPlatformIo`当前未提供等价`argv`接口，Linux继续具名返回`ace.sys/lane-unavailable`。
- **Linux `native` / `A2R`缺口与既有测试边界**：按r8批准口径，C04首批承诺范围为Linux AV；Linux `native`与`A2R`外部事件发布路径留待后续对账；`experimental/ace/crates/m2-build/tests/compat_selection.rs`原有Windows硬编码`o.target.env = "gnu"`断言未在Linux运行，不冒充覆盖。

### 13.4 独立复审

- 格式健康：全部新增测试（`p1007_linux_provider.rs`、`p1007_linux_sdk.rs`）、`rust_import.rs`、`prepare-av-providers.rs`、`manual.rs`、`plan.rs`、`provider_build_cache.rs`、`compat.rs`、`recipe.rs`、`rust_project.rs`均为0 `rustfmt` diffs；`rust_provider.rs`（10）、`link.rs`（1）、`driver.rs`（2）维持基线原有漂移数，零新增漂移。
- 编译与安全健康：`auto-bindgen`、`ace-abi`、`ace-m2-build`在Windows与Linux均0警告，`ace-core`/`ace-foreign-contract`/`auto-lang-ace-host`零新增警告；diff扫描无调试打印、无workaround；修复后全套Windows、WSL与Aunix实机用例均在终稿提交重跑全绿。
- 下一步按r8顺序进`T-C05`（在WSL Ubuntu-22.04 / ROS2 Humble以真实`rclrs`连接`AceEventHostCtx`＋`ForeignView`验证`AddTwoInts`与`Image`收发及零额外载荷复制）。

## 14. T-C05 实施与独立复审（2026-12-08）

**实现**（分支提交`bf30501570`，基面`77db0cb9cf`）：打通Linux glibc下的真实ROS2 Humble（`rclrs 0.8.0` / `ros-env 0.3.0` / `async-std 1.13.2`）provider ABI、事件与零拷贝视图通道，并在WSL `Ubuntu-22.04`（`ROS_DOMAIN_ID=208`、`ROS_LOCALHOST_ONLY=1`、`RMW_IMPLEMENTATION=rmw_fastrtps_cpp`）实机通过全套正反例。根`Cargo.toml`与`experimental/ace/Cargo.toml`保持零ROS2依赖（仅通过`ros2_humble.rs`内的`// auto-ffi dep`按需闭环构建）。

### 14.1 ROS2 provider与生命周期关键设计

| 文件 | 实现要点 |
|---|---|
| `experimental/ace/crates/abi/rustside/ros2_humble.rs` | `target=x86_64-unknown-linux-gnu` / `profile=ros2-humble.v1`，零`async fn`、零`dyn` trait对象；内含`CountingAlloc`（`#[global_allocator]`统计Rust侧`>= threshold`大分配）与`OWNED_IMAGES`（`OwnedImage::Rmw(Box<rmw::Image>)`持有C分配`Sequence<u8>`，负控`copy_mode=1`转为`OwnedImage::Copied(Vec<u8>)`）。导出12个入口：`ros_init(node_name, generation)`、`ros_set_topic`、`ros_meter_begin`、`ros_meter_stat`、`ros_pub_prepare`、`ros_wait_received`、`ros_pub_image`、`ros_sub_image_start`、`ros_sub_recv`、`ros_sub_stop`、`ros_add_two_ints`、`ros_shutdown`。所有`form=pure`函数以`&str`为首参以匹配`av.rs` `ForeignCallable`；`ros_sub_image_start`将`rt.generation`写入`ace_sub_push_view(..., gen, release_rmw_image)`以匹配`ForeignViewTable`代次；`ros_pub_image`复用已准备的Reliable/BestEffort publisher并直接以`rclrs::rosidl_runtime_rs::Sequence::<u8>::new(len)`就地填充C序列 |
| `experimental/ace/crates/abi/src/rust_provider.rs` | 暴露`ros2_humble_provider_source()`并新增单测`ros2_humble_imports_as_linux_manifest_and_rejects_tampered_shape`（核对target/三项`dep`/10+入口合同准入，及篡改`ros_add_two_ints`为`form=pure`时的具名拒绝） |
| `experimental/ace/crates/abi/Cargo.toml` / `tests/p1007_ros2_provider.rs` | Linux/glibc `#[ignore]`集成套件，内设宿主侧`HOST_ALLOC`计量、`ChildGuard`进程组清理（POSIX libc `kill(-pgid, 15/9)`）、`/var/tmp/p1007-ros2-provider`持久缓存（避免继承`$HOME/.cargo/config.toml`源替换），以及跨测试`ManuallyDrop<F0Session>`防止`libfastrtps`在`dlclose`时发生进程内C++单例析构故障；`ros_init`/`ros_shutdown`在每腿间完整重初始化与回收ROS2线程和句柄 |

### 14.2 终稿实机验证与计量数字（格式化提交`bf30501570`后重跑全绿）

| 检查项与命令 | 结果与实测数据 |
|---|---|
| ELF64动态检查（`inspect_rust_elf_cdylib`） | `libprovider_unit.so`包含全部`ros2_*_v1`动态导出符号，`DT_NEEDED`同时包含`librcl.so*`与`libc.so*` |
| Windows `ace-abi --lib` & `conformance p1007_event` | `ace-abi --lib` **58通过/0失败**（含`ros2_humble_imports_as_linux_manifest_and_rejects_tampered_shape`）；`p1007_event` **14通过/0失败**（291 filtered out） |
| WSL `ace-abi --lib`（`ros2_humble`合同单测） | **1通过/0失败**（0.00s，0新增警告） |
| WSL `p1007_ros2_provider`（1/3：`AddTwoInts`） | 对端`/opt/ros/humble/lib/demo_nodes_cpp/add_two_ints_server`：输出`1` / `42` / `-12`；缺失服务`/p1007/c05_absent_service`干净超时返回status `-110`；`ros_shutdown`干净退出 |
| WSL `p1007_ros2_provider`（2/3：`Image`收发与分配计量） | `64 KiB`（`65536` B）与`1 MiB`（`1048576` B）零拷贝正控（Reliable QoS＋独立`rclpy`订阅者逐字节校验和`OK`）：provider侧`large_allocs = 0`（`provider_64k_large=0`、`provider_1m_large=0`），宿主侧`host_large = 0`；provider侧显式多复制负控（`copy_mode=1`）：`large=1, bytes=1048576`；宿主侧`view_materialize`负控：`large=1, bytes=1048576`；**外部C库（`rcl`/`rmw`/`FastDDS`）内部分配显式报告为`unknown`（不声称为0）** |
| WSL `p1007_ros2_provider`（3/3：QoS/类型错配与关闭释放） | QoS不兼容（BestEffort pub vs Reliable sub）与类型错配（`rclpy`发`std_msgs/String`、Auto订`rmw::Image`）均干净失败于status `-110`；`shutdown`释放：发3帧`64 KiB`仅消费1帧（`live_before == 2`），直接`ros_shutdown(0).wait`后`live_after == 0`且`after_rel >= before_rel + 3` |
| 孤儿进程核查（`pgrep -af`） | `NO_STRAY_ROS_PROCS`（测试后零残留ROS/Python测试进程）；集成套件总计 **3通过/0失败**（5.63s） |

### 14.3 独立复审与Phase C完结声明

- **格式与健康**：`rustfmt --edition 2021 --check`对新增的`ros2_humble.rs`与`p1007_ros2_provider.rs`均为**0 diffs**；`rust_provider.rs`在基线末尾之后零新增格式漂移；`ace-abi`在Windows与Linux均**0新增编译警告**；diff无多余调试输出、无workaround、`Cargo.toml`未引入ROS2工作区依赖；终稿格式化后WSL与Windows全部复跑通过。
- **Phase C状态**：至此设计76阶段目标（`T-C00`..`T-C05`）全部完成并独立复审，暂停于Phase C闸门，等待用户对后续B批与合并的明确授权。
