---
plan_id: PLAN-1157
status: archived
feature_name: ACE 宿主状态携带内建（shell.host/1 的 state_save 与类型化读取）
author: [ZCode]
created_at: 2026-11-28
updated_at: 2026-11-29
plan_revision: 9
current_step: 6
total_steps: 6
depends_on: [PLAN-1150]
supersedes_spec_components: [docs/specs/ace-migration/m2-host.md, docs/specs/ace-migration/m2-os-apps.md]
new_spec_components: []
touched_goals: [GOAL-003]
affects: [ace-migration/m2-host]
---

# [PLAN-1157] ACE 宿主状态携带内建（shell.host/1 的 state_save 与类型化读取）

## 0. 变更摘要

[Design 62](../../design/62-ace-host-callback-lane.md) 阶段 2 的首个计划。给 `shell.host/1` 内建目录加六个状态携带内建：`state_save(key, value)` 把一个脚本值交给嵌入宿主的携带表，`state_load(key)` 把宿主保存的容器交回成动态值，另有四个按类型的读取（`state_load_int`、`state_load_text`、`state_load_bool`、`state_load_float`）把保存过的标量交回成静态类型。公开桥 `ShellHost` 加两个带默认实现的方法。不改 `HostCall` 的指令形状，不新增 MIR/ABC 指令。

交付后，auto-shell PLAN-084 的 T-03 让交互会话在 AV 上跨提交保留绑定：宿主在每次提交末尾生成保存尾巴，在下一次提交开头按类型还原。

**范围比 Design 62 第 2 版的阶段 2 小**：第 2 版设想的是「可携带文本的会话」，即扩展 PLAN-970 的公开会话 API。PLAN-1150 落地后，会话内的回调与 console 已经在 `run_shell_script` 上具备，执行中的取消在宿主回调前后被观察（§4 的探针），剩下的只有值无法跨运行携带。所以本计划只交付这一项，PLAN-970 的会话模型不动。

## 1. 目标

- 脚本能把一个值交给宿主保存：标量按类型到达，其余（列表、对象、记录、动态值，含带浮点成员的）转成 JSON 文本。
- 脚本能在后一次运行里取回：容器是可按下标和字段名访问的动态值；整数、文本、布尔、浮点取回后仍是静态类型，可以直接 `print` 与运算。
- 不实现这两个方法的宿主得到具名失败，不是静默的空值。
- 非目标：扩展 `auto_lang_core::ace_session`（PLAN-970 的冻结声明集模型）；动态值上的 `.len()`、`.to_str()` 与 `for … in`；动态浮点的算术；类型化列表与名义记录按原类型取回；`I64`、`U32`、`char` 等类型的读取条目；宿主侧携带表的生命周期与会话隔离（属嵌入宿主）；函数声明的携带（属嵌入宿主，经源码还原）；子进程的取消与回收（属宿主）。

## 2. 架构方案

沿 [PLAN-1150](1150-ace-host-shell-callback-lane.md) 的机制：源级目录把六个名字映射到固定宿主符号，降级为宿主 import，执行器在 `PlatformCall` 分支分流。

`state_save` 的值形参记 `Dyn`，按 `json.stringify` 的既有规则在调用点放行任何值类型并擦除：解析器对 `Dyn` 形参放行后经 `coerce_dynamic` 产生 `DynCast`，降级发出既有的 `DynPack`。这条车道的模块是闭包 profile，`collections()` 为真，降级臂、MIR 校验的 `dynamic_values()` 与 ABC 的闭包族都已在位——没有一道门需要放开，也不因此授予脚本 `json.value/1`。执行器看擦除后的值的运行期形状：标量按类型交给宿主，其余经 `auto.json.stringify.v1` 转成 JSON 文本。读取时宿主交回 JSON 文本，`state_load` 经 `auto.json.parse.v1` 变成动态值，四个类型化读取在解析后的值上取标量并做形状核对。

## 3. 技术栈

- `experimental/ace/crates/core/src/source/shell_ops.rs`：目录与重载选择。
- `experimental/ace/crates/core/src/source/resolve.rs`：宿主内建调用点的动态实参擦除，以及函数值的具名拒绝。
- `experimental/ace/crates/av-core/src/shell_host.rs`：规格表、准入、分派、提供者 trait 的 `save`/`load` 与 `StateValue`。
- `experimental/ace/crates/av-core/src/json_value.rs`：序列化的 `F32` 分支。
- `experimental/ace/crates/av-core/src/av.rs`：`PlatformCall` 分支按符号分派，本计划不改它。
- `crates/auto-lang-ace-host/src/shell_bridge.rs`：公开桥。

## 4. 需求分析与背景调查

**授权**：用户 2026-11-28 在 auto-shell PLAN-084 上选定「补 auto-lang 接口，保持 PLAN-084 的验收不变」，并授权本会话在 auto-lang 另起计划、经独立评审与合入后回到 PLAN-084（PLAN-084 §4 的授权扩展）。本计划是 Design 62 阶段 2 的交付，沿同一授权。

**背景**（auto-shell PLAN-084 §8.10 的实测，候选 `av` 路径，auto-lang 主线 `26acc694c`）：

- `run_shell_script` 是无状态入口：每次运行从空程序开始，脚本里声明的变量与函数在运行结束后不存在。PLAN-084 的 V-03 要求同一会话的下一次提交能读到上一次的绑定。
- 宿主无法按名字取脚本的变量值，没有反射接口。值只能由脚本自己交出来，所以需要一对内建。
- 已有的机制：`json.stringify(value)` 的参数记 `Dyn`，在调用点对任何实参类型放行并擦除；`shell_query` 的返回就是经 `auto.json.parse.v1` 得到的动态值。脚本层的 `json.*` 名字在这条车道上默认不在作用域里（主线探针：`bind/source.undefined: no local named json in scope`），本计划的两个内建在执行器内部调用这两个符号，脚本只需要 `shell.host/1`。
- 取回成动态值的标量不好用（主线探针，经 `shell_query` 交回 JSON 后观察）：数字元素加整数可以（`rows[0] + 1` 得 2）；`rows[0] + ""` 是运行期陷阱 `run/av.trap/DynTypeMismatch`；`rows[0].to_str()` 与 `rows.len()` 是 `bind/source.undefined`；`print(rows[0])` 是 `bind/source.console-argument`。所以标量必须按类型读取。
- 动态算术只有整数：`rows[0] + rows[1]` 对 `[1,2]` 得 3，对 `[1.5,2.5]` 是 `DynTypeMismatch`，`rows[0] < rows[1]` 对浮点同样是陷阱。这是 `shell_query` 就有的性质，与状态携带无关；类型化列表 `[1.5, 2.5]` 的加法正常（得 4）。
- 字面量 `7.5` 是 `F32`，`5` 是 `I32`；整数超出 32 位是源码诊断。
- 记录列表没有现成办法转成文本交给宿主：`export` 只有文本重载，f-string 对动态值是运行期陷阱，而且 `export` 会写进程环境变量。

**取消的观察点**（有界探针，仓外，只经两个公开 crate 嵌入，对 auto-lang 主线 `26acc694c`，dev 构建，2026-11-28 实测；一次运行 182 s）：

| 腿 | 脚本与设置 | 结局 | 用时 | 宿主回调次数 |
|---|---|---|---|---|
| A | 每次回调 2 ms 的循环（至多十万次），不取消 | `ResourceDenied(InstrSteps)` | 177 s | 71,428 |
| B | 同上，300 ms 时置位取消标志 | `Cancelled`，此前的输出保留在 console | 300 ms | 117 |
| C | 纯计算循环，不取消 | `ResourceDenied(InstrSteps)` | 1.5 s | 0 |
| D | 纯计算循环，50 ms 时置位 | `Cancelled` | 50 ms | 0 |
| E | 每次回调 2 ms 的循环，标志预先置位 | `Cancelled` | 12 ms | 0 |
| F | 每次回调 2000 ms 的循环，300 ms 时置位（回调在途） | `Cancelled` | 2007 ms | 1 |

读法：取消标志由调度器轮询，纯计算之间与回调返回之后都当拍可见（B、D）；回调在途时不被打破，要等回调自己返回（F）；燃料预算只数指令不数墙钟（A），时间上限只有 `wall`。

**T-01 机制核实**（仓外探针 `plan-artifacts/plan-1157/probe`，只经两个公开 crate，对工作树里的实现；结论已由 §6 的车道、单元与桥用例固化）：

| 核实项 | 实测 |
|---|---|
| 调用点擦除能否走通 | 能，且不需要动任何一道门。整数、布尔、浮点、文本（自有与视图）、类型化列表、动态值、对象字面量、`nil` 都经 `state_save` 保存成功 |
| 宿主收到什么 | 按运行期形状：`5` 是 `Int(5)`，`7.5` 是 `Float(7.5)`，`"你好"` 是 `Text`，`[1,2,3]` 是 `Records("[1,2,3]")`，记录是它的 JSON；从动态值里取出的标量成员也是标量（`rows[0].n` 是 `Int(3)`），`rows[0]` 是 `Records("{\"name\":\"a.txt\",\"n\":3}")` |
| 保存之后原绑定 | 仍可用：保存后 `print(n)`、`xs.len()`、`xs.push(3)` 都正常（交给宿主的是副本） |
| 不能擦除的值 | 函数与闭包：校验期 `verify.dyn-cast`，没有跨度。第 1 版漏了这一条，第 2 版改为在解析处具名拒绝（§5.1）。第 3 版只看直接的函数实参，装在列表里的函数漏了过去，落到校验器的 `mir.dyn.whitelist`（有 MIR 的位置，没有源码跨度）；第 4 版改为按实参的类型递归判断（T-05 第一轮 R-03） |
| `Unit` | 不是值：`state_save("u", f())` 其中 `f` 无返回值，得 `source.shell-host-argument`，没有 `(str, unit)` 的重载 |
| `char` 与变体 | 运行期具名失败：`auto.shell.save.v1: value cannot be serialized: json.stringify: cannot serialize char`，变体是 `cannot serialize variant`（`enum` 的臂、`Some(1)`、`None`，装在列表或对象里也一样），宿主没被调用。第 3 版把变体列在可擦除的值域里，是错的：能擦除不等于能序列化（T-05 第一轮 R-02） |
| 保存侧的上限 | 没有「节点预算」这回事。七万元素的列表字面量在校验期就被拒（`Resource { TableEntries }`：函数表项 210,013 超过冻结预算 65,536）；循环 `push` 到第 65,537 个元素时得 `Resource { ListElems }`——两者都到不了保存；列表字面量的边界约 21,841 个元素（每个占三个表项，加上 13 个固定项）。序列化的深度上限（256）其实到不了：擦除白名单先在第 256 层拒绝打包。序列化只有深度上限；文本预算要在标量与 JSON 两条路径上各查一次（第 1 版漏了标量路径）。**缺省指令预算下，拼接出来的文本到不了保存侧的文本预算**（装在容器里的转义字符、`system()` 交回的文本与数字到得了，见下面两行与 §5.2）：拼接按字节计步，600 字节翻倍十轮（614,400 字节）先得 `InstrSteps`，九轮（307,200 字节）能到宿主；第 3 版的 V-06 保存侧两腿就是先死在 `InstrSteps` 上的，用例断言的是「任意 `Resource`」，所以绿着却没有证明任何事（T-05 第一轮 R-01） |
| 读取侧的上限 | 擦除只接纳 127 层嵌套（值树高 128）：第 128 层起的合法 JSON 得具名失败 `… is not valid JSON: json.parse: value erasure rejected (av.resource.dyn-depth)`；52,426 个整数的列表可以读回、52,427 个得 `Resource { SlotBytes }`（边界随脚本自己的槽位移动），保存能接受的最长列表读不回整份；`state_load_float` 读 `1e39` 原本交回无穷（T-05 第一轮 R-04；边界数值由第二轮 R-15、R-16 校正） |
| 第二轮评审的实测 | 从宿主读回再保存的值能到保存侧的文本上限（数字按位置重写：3,461 个 `1e-300` 超限）；窄整数 `u8`/`i8`/`u32` 落到校验器且没有跨度，`i64`/`u64` 造得出来，`i64` 以裸文本到达宿主；`5.0 % 0.0` 得 `NaN` 而不陷阱，保存成 `[NaN]` 并报告成功；`\ud83d\ude00` 读回两个替换字符；擦除接纳 127 层嵌套、活槽位边界 52,426 个整数、列表字面量边界约 21,841 个元素（T-05 第二轮 R-11～R-18） |
| 第三轮评审的实测 | 静态元素类型为 `Dyn` 的容器（对象字面量、混合列表 `[1, 7i64]`）的类型里没有叶子可查：`i64` 作为 JSON 数字携带（`[1,7]`；超出 32 位读回是双精度，`rows[1] + 0` 得 `DynTypeMismatch`，在 32 位内得 7），`u64` 在保存处被拒（`cannot serialize u64`），窄整数由校验器在字面量的擦除处拒绝（`mir.dyn.whitelist`，没有跨度，没有 `state_save` 时一样）；脚本自己算出的 `double`（300 次除法，打印成 318 个字符）放进列表字面量，3,280 个是 1,046,321 字节、可以保存，3,290 个 `DynTypeNodes`，都在缺省预算下、宿主零调用——保存侧文本上限能否到达取决于字节怎么产生，不取决于值的来历；借用来的文本元素直接作实参得 `verify/verify.view-escape`（T-05 第三轮 R-21～R-23） |
| 第四轮评审的实测 | 保存量的是 JSON 文本，没按步付过钱的字节能把它推过线：对象字面量里一段 524,285 个换行的文本（每个换行写成 2 字节）在缺省预算下得 `DynTypeNodes`，宿主零调用，524,284 个恰好 1,048,576 字节、第 524,366 步保存成功；174,762 个控制字符（每个 6 字节）同样超限；`system()` 交回的文本字节不按长度计步——30 万行（裸着 899,999 字节，能保存）装进对象字面量，一次 `run` 之后就超限。裸文本与拼接出来的文本仍到不了（T-05 第四轮 R-27） |
| 容器里的浮点 | 第 1 版没发现：序列化器没有 `F32` 分支，`[1.5, 2.5]` 原本得 `cannot serialize f32`。第 2 版补上这一个分支 |
| 宿主追加的尾巴 | 裸表达式语句后面再接 `state_save(..)` 编译运行都正常；`var n = n + 1` 在同一作用域重新声明是允许的（得 6）；前导里的变量与用户新声明的同名 `fn` 冲突（`text/source.syntax`） |
| 列表字面量的所有权 | `[s, s]` 得 `source.move-required`，元素要用新值（`[s + "", s + ""]`）或 `.move` |
| 文本切片 | `s[0..2]` 按 Unicode 标量计，不是字节 |

## 5. 详细设计

### 5.1 内建目录

能力位与类别仍是 `shell.host/1`，与 PLAN-1150 的六个内建相同。

| 脚本里的调用 | 符号 | 入 | 出 | 语义 |
|---|---|---|---|---|
| `state_save(key, value)` | `auto.shell.save.v1` | `Str`、`Dyn` | `Unit` | 值交给宿主；值形参放行任何值类型并在调用点擦除 |
| `state_load(key)` | `auto.shell.load.v1` | `Str` | `Dyn` | 取回容器等动态值 |
| `state_load_int(key)` | `auto.shell.load-int.v1` | `Str` | `I32` | 取回整数 |
| `state_load_text(key)` | `auto.shell.load-text.v1` | `Str` | `Str`（自有） | 取回文本 |
| `state_load_bool(key)` | `auto.shell.load-bool.v1` | `Str` | `Bool` | 取回布尔 |
| `state_load_float(key)` | `auto.shell.load-float.v1` | `Str` | `F32` | 取回浮点 |

- **可携带的值域**：能携带的叶子只有 `int`、`bool`、`float`、`double`、`char`、两种文本值、`nil` 与动态值；列表、元组、对象、变体与记录按它们装的东西判断，递归类型不会绕过。实参的类型里只要有别的叶子——函数、窄整数（`u8`、`i8`、`u32`）、64 位整数（`i64`、`u64`：能擦除，但没有类型化读取）、任务句柄与 future（`Task`、`TaskRef`、`ask` 的 future、`Deferred`——其中 `TaskRef` 与 `Deferred` 两种是按代码读出的）——解析器就在调用处给出 `source.shell-host-argument`（`shell host builtin \`state_save\` cannot carry a value of type <实参类型> (<叶子>) : …`，原因是三者之一：`a function is carried as source`、`only \`int\` has a typed read, not <叶子>`、`<叶子> is not a value that can be saved or read back`），带实参的跨度，不留给校验器（校验器对窄整数的拒绝没有源码跨度）。这是裸着或装在**类型化**容器里（`[i64]`、`(int, i64)`、记录字段、变体载荷）的情形。静态元素类型为 `Dyn` 的容器——对象字面量、混合的列表字面量 `[1, 7i64]`——的类型里没有叶子可查，里面的东西留给字面量自己的擦除与保存：函数与窄整数由校验器在擦除处拒绝（函数带跨度：`verify/verify.dyn-cast`；窄整数不带：`mir.dyn.whitelist`，没有 `state_save` 时结果相同）；`i64` 作为 JSON 数字携带，读回时在 32 位之内是 `int`（`[1, 7i64]` 读回后 `rows[1] + 0` 得 7），超出 32 位是双精度（`[1, 5000000000i64]` 读回后 `rows[1] + 0` 得 `run/av.trap/DynTypeMismatch`）；`u64` 在保存处被拒（`json.stringify: cannot serialize u64`，见「错误」）。借用来的文本元素直接作实参（`state_save("k", xs[0])`、`xs.get(0)`、`for x in xs` 的循环变量）由校验器以 `verify/verify.view-escape` 拒绝（跨度经桥带到实参），与 `var y = xs[0]` 在绑定期被拒是同一条规则。`Unit` 从来不是值，没有对应的重载。可擦除不等于可保存：`char` 与变体在运行期被序列化器拒绝（§5.2）。
- 名字归属与六个内建相同：裸名，仅在嵌入方请求 `shell.host/1` 时参与解析；脚本自己的同名函数优先。
- `Unit` 结果沿 `exit` 的惯例：import 签名记 `I32`，作为表达式语句可以出现在任何位置。
- 读取只认 `I32`、`Str`、`Bool`、`F32` 四种静态类型：这条车道的字面量与变量就是这四种。

### 5.2 执行

- `state_save`：擦除后的值按运行期形状分流——整数、布尔、`F32`、`F64`、文本成为对应类型的宿主值（`F64` 保持精度，`F32` 展宽：`0.1` 到宿主是 `0.10000000149011612`）；其余（列表、对象、记录、元组、动态值）经 `auto.json.stringify.v1` 取 JSON 文本成为记录值，交到宿主的一定是合法的 JSON。保存侧的上限只有两种，都是 `HostError::Resource`：文本或 JSON 文本超过 1 MiB；序列化深度超过 json 原生的 256（其实到不了：前端栈够大时擦除白名单先在第 256 层拒绝打包，255 层能保存；公开桥缺省的 16 MiB 前端栈上 194 层起进程先因栈溢出中止）。保存没有节点预算。文本上限能否到达取决于字节是怎么产生的，不取决于值的来历：保存量的是 JSON 文本，缺省预算下凡是没按步付过钱的字节都可能把它推过线。裸文本不能（拼接按字节计步，600 字节翻倍九轮是 307,200 字节、第 614,022 步到宿主，十轮先得 `InstrSteps`）；装在容器里有三个来源到得了：数字从二进制值重新写出（json 原语按位置写出数字，`1e-300` 是 302 字节，3,460 个这样的元素是 1,048,381 字节、可以保存，3,461 个超限；脚本自己算的 `double` 放进列表字面量，3,280 个是 1,046,321 字节、可以保存，3,290 个超限，宿主零调用）；文本里要转义的字符每个 2 或 6 字节（对象字面量里 524,284 个换行的文本恰好 1,048,576 字节、可以保存，524,285 个超限；174,761 个控制字符可以，174,762 个超限）；宿主交回的文本（`system()` 的输出、`state_load_text` 读回的）字节不按长度计步（30 万行裸着 899,999 字节、能保存，装进对象字面量后一次 `run` 之后就超限）。保存不了的值是带符号的具名失败，宿主没被调用：`char`、变体（`cannot serialize char`、`variant`），`Dyn` 元素容器里的 `u64`（`cannot serialize u64`，§5.1），以及不是有限值的数（`5.0 % 0.0` 得 `NaN`、`f32` 上限的两倍得 `inf`，裸着或装在容器里：`a number that is not finite has no JSON spelling`——否则会以 `[NaN]` 这样的文本到达宿主，读回时被拒）。然后调用宿主；宿主的拒绝或失败照 `shell.host/1` 的惯例成为 `ExecOutcome::Error`。保存交给宿主的是副本，脚本自己的绑定在调用之后照常可用。
- 读取：取宿主交回的 JSON 文本（恰好 1 MiB 可以，多 1 字节是 `Resource`），经 `auto.json.parse.v1` 变成值；解析器的节点预算（65,536）超限是 `Resource`；擦除只接纳 127 层嵌套（值树高 128），第 128 层起合法 JSON 也得具名失败 `<symbol>: state for `<key>` is not valid JSON: json.parse: value erasure rejected (av.resource.dyn-depth)`；不是 JSON——包括空串与纯空白——是带符号与键的具名失败 `<symbol>: state for `<key>` is not valid JSON: …`。`state_load` 直接交回解析得到的动态值（取回的列表受运行期 8 MiB 活槽位预算约束：52,426 个整数可以、52,427 个得 `Resource { SlotBytes }`，边界随脚本自己的槽位移动）；四个类型化读取在解析后的值上取对应标量，形状不符是具名失败 `<symbol>: state for `<key>` is not <an integer | text | a bool | a number>`。`state_load_float` 接受整数写法（`2` 读成 `2.0`）；超出 `float` 上限的数（`1e39`）是具名失败 `… is not a finite number`，不交回无穷；小于下限的数（`1e-50`）读成 `0`。`state_load_int` 对 `1.5`、`2.0`、`1e2`（解析器把它们当成双精度）与超出 32 位的整数拒绝。宿主文本里的 `\u` 转义不配对代理对（`"\ud83d\ude00"` 读回两个替换字符）：宿主携带非 BMP 文本要写 UTF-8。
- 键不存在由宿主报告（宿主的 `load` 返回错误），成为具名失败；没有「空串当空列表」的特例。
- 宿主的 `load` 交回的必须是 JSON：文本带引号，标量是它的 JSON 写法（`5`、`true`、`1.5`）。宿主怎么存是它自己的事。
- 资源结局的类别各有其名：文本预算与节点预算的 `Resource` 报 `DynTypeNodes`（与 PLAN-1150 相同）；`ListElems`、`TableEntries`、`SlotBytes`、`InstrSteps` 是列表、函数表、活槽位与指令预算自己的类别。
- 取消与重入同车道：分派前查取消标志；回调在途时再次触达得 `host.reentry`。宿主在 `save` 里自己置位的标志让运行在下一条语句之前以 `Cancelled` 结束，宿主不再被调用；`save` 或 `load` panic 时在途标志与挂载都不留。
- 什么都不打印。

### 5.3 执行中的取消（实测，随本计划写进规范）

六个内建沿 §4 的观察点，不新增取消机制：

- 分派前查标志：预置的标志在第一次回调之前就被看到（探针 E，12 ms，回调 0 次）。`state_save` 与五个读取都不会触达宿主。
- 这些内建的回调是即时的，没有子进程；在途回调的窗口（探针 F，2000 ms 的回调跑完才 `Cancelled`）在这里不出现。
- 规范边界节写明三件事：标志在计算之间与回调返回之后当拍可见；在途回调不被打断，打断子进程属宿主；燃料不数墙钟，时间上限靠 `wall`。

### 5.4 公开桥

```rust
pub enum StateValue { Text(String), Int(i32), Bool(bool), Float(f64), Records(String) }
pub trait ShellHost {
    // …PLAN-1150 的四个方法…
    fn save(&mut self, key: &str, value: StateValue) -> Result<(), ShellHostError>; // 默认：具名失败
    fn load(&mut self, key: &str) -> Result<String, ShellHostError>;                  // 默认：具名失败
}
```

默认实现返回 `ShellHostError::Failed(NO_STATE_CARRY)`，经桥成为运行结局 `Diagnostic { stage: "run", code: "av.error", message: "shell.failed: state carry is not supported by this host" }`；车道层直接挂宿主时消息没有 `shell.failed:` 前缀（前缀属于桥的错误类型，与 PLAN-1150 的拒绝相同）。不携带状态的宿主不用改。执行器的提供者 trait（av-core）有对应的一对方法与默认实现，桥的适配器原样转发；桥的 `StateValue` 是自己的公开类型，公开项里不出现 av-core 的类型（执行器值的转换是私有的 `from_inner`）。

**嵌入宿主用这对内建携带会话绑定时的四条约束**（auto-shell PLAN-084 的 T-03 据此实施，随 SD-01 写进规范）：

1. 函数声明经前导源码还原，不走携带表；类型里有不可携带叶子的绑定不能保存——闭包字面量初始化的变量，或列表、元组里装着函数的变量——宿主生成的保存尾巴要把它排除在外。
2. 前导里的变量与用户新声明的同名 `fn` 冲突（`text/source.syntax`）：提交里出现 `fn X` 的声明时，宿主把绑定 `X` 从前导里去掉。
3. 同一作用域里重新声明变量是允许的，初始化式看得到先前的绑定（`var n = n + 1` 得 6）；其余绑定可以原样带回。
4. 裸表达式语句后面可以接保存尾巴；只有最后一条语句才可能是显示用的非 Unit 表达式，这一点与尾巴不冲突。

### 5.5 执行契约

| 字段 | 内容 |
|---|---|
| 规则与边界 | AC-01～05。动态值上的限制同 PLAN-1150；标量必须经类型化读取才有静态类型 |
| 实际路径 | 裸名调用 → 目录（`state_save` 的值形参放行任何值类型并擦除；实参类型里有任何不可携带的叶子即具名拒绝）→ 宿主 import → `PlatformCall` → 执行器分支 → `ShellHost::save`/`load` |
| 所有权与状态 | 交给宿主的是脱离 arena 的值的副本；取回的值是 json 解析器产生的自有值，随帧释放 |
| 区分性用例 | 错误实现有七类：把标量也转成 JSON 文本交给宿主；类型化读取不核对形状；默认实现返回成功而不报错；序列化器缺 `F32` 分支；去掉 JSON 路径上的文本预算检查；把不是有限值的数写成 `NaN` 交出去；只拒绝函数、放过窄整数。见 §6 的 V-02、V-04、V-05、V-12、V-06、V-01 |

### 规范增量

| delta_id | 操作 | 目标 | 当前与交付规则 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-host.md` 的 PLAN-1150 节 | 另起「PLAN-1157」小节，接在同一张面表之后：内建目录行加六个符号与可携带的值域（叶子白名单，裸着或装在类型化容器里时按整个实参类型在调用处拒绝；`Dyn` 元素容器里的 64 位整数按实测写明）；保存一行写明运行期形状的分流、合法 JSON 的保证、非有限数的拒绝与文本上限按字节的产生方式分述（文本计步到不了，数字按位置写出、够多就到得了）；读取一行写明 `load` 的 JSON 写法、擦除深度、活槽位、超出或低于 `float` 范围的数、`state_load_int` 对 `2.0` 与 `1e2` 的拒绝、代理对转义的边界；错误行写明形状不符、非 JSON 与序列化不了的值的具名失败；上限行写明保存侧的两种上限、读取侧的各道上限，以及`ListElems`、`TableEntries` 发生在保存之前；公开桥行加 `save`/`load`/`StateValue`、默认失败的结局形态与嵌入宿主的四条约束；永久验证行列出用例与固定组，并写明 `ace-host` 是共享同一批工具的宿主一致性组、不含这些用例；边界节把「会话里的文本状态……未交付」一条改成已交付的措辞，并写明执行中取消的观察点、动态浮点没有算术、不可携带的叶子 | 让嵌入宿主能在多次运行之间携带值 | AC-01～05 |
| SD-02 | modify | `docs/specs/ace-migration/m2-os-apps.md` 的 984/SHELL 节 | 「会话内回调与执行中取消留待 Design 62 阶段 2」改为：值跨运行携带由 PLAN-1157 交付，链接到 m2-host 的小节；未验证项保持原样 | 这一句在 PLAN-1157 之后不再成立 | AC-01～05 |

## 6. 测试设计

以下为拟执行；T-02、T-03 落地后在本节下记实测。新用例每条在 10 秒内完成；日常测试不调 rustc。固定组：`cargo t ace-av`、`ace-facade`、`ace-source`、`ace-host`。

| 用例 | AC / 不变量 | 输入或设置 | 入口 | 可观察的预期 | 覆盖边界 |
|---|---|---|---|---|---|
| V-01 | AC-01，名字归属与值域 | 带 `shell.host/1` 的脚本调用六个内建；另备不带能力位、脚本自定义同名函数、键或元数不对、`Unit` 值、函数值、装着函数的列表／列表的列表／元组／变体载荷、窄整数（`1u8`、`1i8`、`1u32`）、64 位整数（`1u64`、`7i64`）、装着 `u8` 的列表与带 `u8` 字段的记录；另备 `Dyn` 元素的容器：混合列表 `[1, 7i64]`、`[1, 5000000000i64]`、`[1, 1u64]`、对象字面量 `{"xs": [1, 7i64]}`、`[1, 1u8]`（有无 `state_save` 各一）、装着函数的对象字面量 `{"f": double}` 与混合列表 `[1, 2, double]` | 普通 Auto 编译入口与车道执行 | 带能力位的解析为六个 import 符号之一；不带的得普通未解析诊断；自定义的按用户函数走且宿主零调用；键或元数不对得 `source.shell-host-argument`；不可携带的叶子得带跨度的同码诊断（`cannot carry a value of type `<实参类型>` (`<叶子>`)`），不是校验器的拒绝。`Dyn` 元素容器里的 `i64` 以 JSON 数字携带（`[1,7]`、`{"xs":[1,7]}`；读回在 32 位内 `rows[1] + 0` 得 7，超出 32 位得 `run/av.trap/DynTypeMismatch`），`u64` 在保存处得 `cannot serialize u64` 且宿主没被调用，`[1, 1u8]` 由校验器在字面量的擦除处拒绝（`mir.dyn.whitelist`，有无调用都一样）；装着函数的两种由校验器的 `verify.dyn-cast` 拒绝，跨度覆盖函数名 | 六个符号各一遍；每个不可携带的叶子各一遍；`Dyn` 元素容器里的四种整数 |
| V-02 | AC-02，按类型交回 | 脚本对不同的键依次保存整数、布尔、浮点、自有文本、文本视图、整数值表达式（六次保存） | 车道执行，带携带表的假宿主 | 宿主依次收到 `Int(5)`、`Bool(true)`、`Float(7.5)`、`Text("你好")`、`Text("你")`、`Int(6)` | 六种值形 |
| V-12 | AC-02，容器与运行期形状 | 脚本保存类型化列表、`shell_query` 的记录、含浮点的列表、嵌套列表、对象字面量、`nil`，以及从记录里取出的标量成员与单条记录；另保存 `double`、元组、名义记录、装着 `nil` 的列表与对象；另保存 `enum` 的臂、`Some(1)`、`None`、装着 `char` 的列表；另保存 `5.0 % 0.0`（裸着、装在列表与记录里）与溢出的数 | 车道执行 | 宿主收到 `Records("[1,2,3]")`、与 `shell_query` 交回的逐字相同的 JSON、`Records("[1.5,2.5]")`、`Records("[[1,2],[3]]")`、`Records("{\"a\":1}")`、`Records("null")`；成员是 `Int(3)` 与 `Text("a.txt")`，单条记录是它的 JSON；`double` 是 `Float(0.1)`，元组是 `Records("{\"0\":1,\"1\":\"a\"}")`，记录是它的 JSON，`nil` 是 `null`。变体、`char` 与不是有限值的数各得 `cannot serialize variant`、`cannot serialize char`、`a number that is not finite has no JSON spelling`，宿主没被调用；文本 `[NaN]` 作为文本照常携带 | 含浮点的容器；保存不了的值 |
| V-03 | AC-03，容器往返 | 第一次运行 `var rows = shell_query(..)` 后 `state_save("rows", rows)`；第二次 `var rows = state_load("rows")`，脚本 `print(rows[0].name + ":" + rows[1].name)` 与 `print((rows[0].n + rows[1].n).to_str())` | 车道执行与桥 | 第二次的 console 恰为 `a.txt:b.txt\n7\n` | 两条记录；嵌套成员 |
| V-04 | AC-03，类型化读取 | 宿主交回 `5`、`"你好"`、`true`、`1.5`、`6`、`1e-50`；另交回 `1.5`、`2.0`、`1e2`、`"x"`、`[]`、超出 32 位的整数给 `state_load_int`，`5` 给 `state_load_text`，`"x"` 给布尔与浮点读取，`1e39` 与 `-1e39` 给浮点读取；交回空串、纯空白、`not json`、`[1,]` 给 `state_load` | 车道执行、av-core 单元与桥 | 前四者取回后 `print` 与运算照常（console 恰为 `5\n你好\ntrue\n1.5\n6\n2\nyes\n`）；`6` 读成浮点得 `6`，`1e-50` 读成 `0`；形状不符是带符号与键的具名失败；超出 `float` 范围的数是 `… is not a finite number`；非 JSON 是带符号的具名失败 | 四种类型；九种错形；四种非 JSON |
| V-05 | AC-04，默认实现 | 只实现 PLAN-1150 四个方法的宿主 | 车道执行与桥 | 六个内建各得 `state carry is not supported by this host`（桥上是 `run/av.error`，消息 `shell.failed: …`），回调一次都没发生 | 六个内建各一遍 |
| V-06 | AC-03，超限 | 宿主交回 1 MiB 加 1 字节；指令预算提到 800 万步后，脚本保存十一轮翻倍后的文本（超过 1 MiB），再保存装着两段 600 KiB 文本的列表；同样的两个脚本在缺省预算（100 万步）下运行；宿主交回 3,460 个与 3,461 个 `1e-300` 的数组，脚本原样再保存；脚本自己算的 `double`（300 次除法）放进列表字面量，3,280 个与 3,290 个，缺省预算；宿主 `run` 交回 30 万行文本，经 `system()` 裸着保存、装进对象字面量再保存；对象字面量装 524,284 个与 524,285 个换行的文本；脚本循环 `push` 到七万元素；两万三千元素的列表字面量；单元层把恰好 1 MiB 与多 1 字节的值交给序列化 | 车道执行、av-core 单元与桥 | 读取是 `Resource { DynTypeNodes }`；提高预算后两个保存都是 `Resource { DynTypeNodes }`，宿主没被调用；缺省预算下两个脚本都是 `Resource { InstrSteps }`，宿主也没被调用；读回的 3,460 个元素（1,048,381 字节）在缺省预算下保存成功，3,461 个是 `Resource { DynTypeNodes }`，宿主只被调用了一次读取；脚本自建的 3,280 个（1,046,321 字节）保存成功，3,290 个是 `Resource { DynTypeNodes }`，宿主没被调用；`system()` 的 30 万行裸着保存成功（`Text`，899,999 字节），装进对象字面量是 `Resource { DynTypeNodes }`，宿主只被调用了一次 `run`；524,284 个换行的文本保存成功（JSON 恰好 1,048,576 字节），524,285 个是 `Resource { DynTypeNodes }`，宿主没被调用；`push` 到第 65,537 个元素是 `Resource { ListElems }`；两万三千元素的字面量（69,000 个表项）在校验期得 `Resource { TableEntries }`；序列化的 JSON 恰好 1 MiB 可以，多 1 字节是 `Resource` | 读取、保存的标量路径、保存的 JSON 路径（车道与单元各一层）、缺省预算下的两种真实结局、宿主值变大、脚本自建的长数列表、装在容器里的转义文本与宿主文本、两种到不了保存的上限 |
| V-13 | AC-03，读取侧的上限 | 宿主交回 130 层嵌套的数组与 60,000 个整数的列表；另交回 `"\ud83d\ude00"` 与原始 UTF-8 的 `"a😀b"` | 车道执行 | 130 层是具名失败 `… is not valid JSON: json.parse: value erasure rejected (av.resource.dyn-depth)`；60,000 个整数是 `Resource { SlotBytes }`；代理对转义读回两个替换字符，原始 UTF-8 逐字往返 | 擦除深度、活槽位、宿主文本的编码 |
| V-07 | AC-05，取消与重入 | 取消标志预置后调用 `state_save` 与 `state_load_int`；宿主在 `save` 里置位运行的取消标志，脚本其后还有 `print`、`shell_run` 与一次读取；宿主在 `save` 里再触达内建；宿主在 `save` 里起一次嵌套的 `run_shell_script`；`save` 与 `load` panic | 车道、av-core 单元、桥 | 预置的标志：`Cancelled` 且宿主没被调用；宿主置位：`Cancelled`，保存之前的输出在，其后的一条都不执行，宿主不再被调用；重入的两种都得 `host.reentry`，外层保存照常完成；panic 之后在途标志与挂载都不留，同一线程的下一次分派照常 | — |
| V-08 | AC-05，同跑 | 脚本 `print`、`state_save`、`print`、`state_load_text`、`print` 交错 | 车道与桥 | console 恰为 `a\nb\nlater\nc\n`，宿主的调用序列是 `save s`、`load s` | — |
| V-09 | AC-05，仓外消费者 | 仓外 consumer 只依赖两个公开 crate，模拟三次提交：第一次保存记录、文本、整数、浮点与两个列表，第二次读取并打印、再保存，第三次读取；另备不实现 `save`/`load` 的宿主、保存函数值的脚本、`char` | `plan-artifacts/plan-1157/` 下的 consumer 与桥用例 | 第二次的 console 恰为 `a.txt:b.txt\n7\n3\n你好\n5\n1.5\n`，第三次得 `6`；反例各得具名诊断 | Windows x64 |
| V-10 | AC-05，既有车道 | 不带新内建的既有用例 | `cargo t ace-av`、`ace-facade`、`ace-source`、`ace-host` | 相对基面逐用例零变化；PLAN-1150 的 19 条车道用例与 14 条桥用例照常通过。`ace-host` 是 `ace-conformance` 自己的套件，与本计划共享同一批工具，作为回归对照一并运行 | 既有用例 |
| V-11 | AC-03，资源终态 | 一次既有保存又有读取的运行 | 车道执行 | arena 账本闭合：分配与释放逐个对应，存活为零 | — |

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | 六个内建在带 `shell.host/1` 时解析为宿主 import；`state_save` 的值形参放行可携带值域里的任何类型，类型里有函数或其他不可携带的叶子（任意深度，裸着或装在类型化容器里）在调用处具名拒绝；不带能力位时不参与解析；脚本自定义的同名函数优先（V-01） |
| AC-02 | work | 整数、布尔、浮点、文本按类型到达宿主，列表、对象、记录、元组与动态值以合法的 JSON 文本到达，含浮点成员的容器也能序列化；可擦除但不在 JSON 值域的类型（`char`、变体）与不是有限值的数是具名失败；`Dyn` 元素容器里的 `u64` 在保存处是具名失败，`i64` 以 JSON 数字携带并在用例里钉住读回的两种结局；分流按运行期形状（V-01、V-02、V-12） |
| AC-03 | work | 容器保存成 JSON、取回后可按下标和字段名访问；标量经类型化读取取回后是静态类型；形状不符、超出 `float` 范围、非 JSON 与超限是具名结局；保存侧的上限在提高的指令预算下得到验证，缺省预算下的真实结局另有一条断言；保存后原绑定仍可用；账本闭合（V-03、V-04、V-06、V-11、V-13） |
| AC-04 | work | 不实现 `save`/`load` 的宿主得到具名失败（V-05） |
| AC-05 | work | 签名不含 ACE 内部类型，公开项里不出现内部 crate 的名字；取消（预置与宿主置位）、panic 安全与重入同车道；console 与两个内建可同跑；仓外消费者跨运行携带成功；既有固定组相对基面零变化（V-07～V-10） |
| AC-06 | review | 独立重放 V-01～V-13，核对 AC-01～05、SD-01、SD-02 与实现一致；未改 `HostCall` 与 MIR/ABC |
| AC-07 | merge | 规范落盘并合入 master；工作树经 wt-guard 清理；auto-shell PLAN-084 收到可定位的交付提交、接口说明与嵌入宿主的四条约束 |

## 8. 执行步骤

着手实施时，先在当前工具的 TODO 面板登记这些任务 ID。实施工作树 `D:/autostack/.wt/lang-1157/auto-lang`，分支 `plan-1157-dev`，基面为主检出的 master。证据放 `D:/autostack/plan-artifacts/plan-1157/`。

- [x] T-01 核实机制并冻结设计
  - owner_stage: work。用仓外探针核实：调用点擦除在这条车道上对哪些值形可用、需不需要放开降级或校验的门；擦除后的值在执行器里能否按运行期形状区分；保存侧有哪些上限、各在何处发生；宿主追加的尾巴与前导会不会与用户的提交冲突。结果与改变设计的发现记在本节下。关联 AC-01～03。
  - 2026-11-29 完成。仓外探针 `plan-artifacts/plan-1157/probe`（只依赖 `auto-lang-core` 与 `auto-lang-ace-host` 两个 path 依赖，指向本工作树；冷构建 99s）。四轮运行：L 腿（`t01-run-1.log`）量擦除与读取，M 腿（`t01-run-2.log`）量上限与余下的值形，N 腿（`t01-run-3.log`）量动态浮点算术，T 腿（`t01-run-4.log`）量宿主尾巴与前导。结果就是 §4「T-01 机制核实」那张表。改变设计的发现三条：函数值不能擦除（改为解析处具名拒绝）、序列化器缺 `F32` 分支（补上）、保存侧没有节点预算（§5.2 与 V-06 改写）。没有需要放开的门，设计冻结在第 2 版。
- [x] T-02 建立目录与分派
  - owner_stage: work。依赖 T-01。在 `shell_ops.rs` 加六个条目与值形参的放行规则；在 `resolve.rs` 的调用点加擦除与函数值的具名拒绝；在 av-core 的规格表、准入与分派里加对应的类型与分支，提供者 trait 加 `save`/`load`、`StateValue` 与默认失败；在 `json_value.rs` 的序列化里补 `F32` 分支。单元与车道用例落地（V-01～V-06、V-11、V-12 与重入）。兑现 AC-01～04。
  - 2026-11-29 完成。改动：`shell_ops.rs` 六个条目与 `Dyn` 形参的放行规则（`Unit` 除外）；`resolve.rs` 调用点对 `Dyn` 形参擦除、函数值具名拒绝；`av-core/src/shell_host.rs` 规格表加 `Param::Dyn` 与 `Ret::Bool`、`Ret::F32`，`StateValue`、`ShellHostProvider::save`/`load` 与默认失败（`NO_STATE_CARRY`），分派里保存按运行期形状分流、两条路径各查 1 MiB，读取经 json 解析器、类型化读取核对形状；`json_value.rs` 序列化加 `F32` 分支（只加这一个分支，文件其余部分不重排）。`av.rs` 没有改：`PlatformCall` 分支按符号分派，新符号落在既有的 `ShellOutcome::Value` 臂上。
  - 用例：目录单元 5 例（`t02-core-2.log`；2 例是新的，1 例由六个符号改成十二个）；av-core 单元 14 例（`t02-avcore-5.log`；新增 5 例：标量与文本预算、默认拒绝、类型化读取与错形、非 JSON 与缺键、`save` 里的重入）；json 序列化单元 1 例（`t02-json-2.log`）；车道 `plan1157_state_carry.rs` 22 例（`t02-lane-11.log`，合计 5.03s），覆盖 V-01～V-06、V-11、V-12；重入在 av-core 单元与桥用例里，车道文件没有重入用例（第 3 版的记录写错了，评审 R-06 指出）。本计划自己的文件里零编译器警告（第 3 版留了一个未用的 `CancelFlag` 导入，评审 R-05 指出，已去掉）。
  - 被实测纠正过的用例预期：文本切片 `s[0..2]` 按标量计（得两个字符）；两万三千元素以上的列表字面量到不了运行（`TableEntries`：每个元素占三个表项，超过冻结预算 65,536），循环 `push` 到第 65,537 个元素得 `ListElems`；资源结局的类别是枚举，`Resource` 一律报 `DynTypeNodes`；`[s, s]` 得 `source.move-required`；动态浮点没有算术（与状态携带无关）。
- [x] T-03 公开桥与用例
  - owner_stage: work。依赖 T-02。桥加 `StateValue` 与两个带默认实现的方法，适配器转发；桥用例落地（V-03～V-09 经 `run_shell_script`）。兑现 AC-05 的桥侧证据。
  - 2026-11-29 完成。`shell_bridge.rs` 加公开的 `StateValue`、`NO_STATE_CARRY`、`ShellHost::save`/`load` 的默认实现（`ShellHostError::Failed`，经桥成为 `shell.failed: …`）与适配器转发；签名不含 ACE 内部类型。用例 `tests/p1157_state_carry_bridge.rs` 8 例（`t03-bridge-4.log`，合计 0.08s，`#![cfg(windows)]`）：三次提交的往返（V-03、V-04：第二次的 console 恰为 `a.txt:b.txt\n7\n3\n你好\n5\n1.5\n`，第三次得 `6`，宿主的调用序列逐项相同）、默认宿主对六个内建的拒绝（V-05：`run/av.error`，消息 `shell.failed: state carry is not supported by this host`）、预置取消标志（V-07）、同跑（V-08）、超限（V-06：`DynTypeNodes`）、函数值的源码诊断、`save` 里起嵌套运行的 `host.reentry`、缺键。PLAN-1150 的 14 例桥用例照常通过（`t03-bridge-p1150.log`）。V-09 的仓外消费者留在 T-04。
- [x] T-04 跑固定组并准备消费者
  - owner_stage: work。依赖 T-03。跑 `cargo t ace-av`、`ace-facade`、`ace-source`、`ace-host`，与基线对照；在证据目录建仓外 consumer 跑 V-09 的三次提交与三个反例。起草 SD-01 与 SD-02。兑现 V-09、V-10。
  - 2026-11-29 完成。四个固定组在分支尖端 `f550b7255` 与基面 `24ab823a1`（与主线的合并基）各跑一轮，逐用例对照（`t04-groups.log`、`groups-{head,base}-{av,rest}/run/results.json`，对照输出 `t04-compare.txt`）。**本分支红而基面绿的用例为 0**。两边都红的 29 条是基线既有红：`ace-av` 的 `c_provider_1125` 8 条与 `py_lane_probe_1094` 7 条、`ace-facade` 的 `p969_t02_console_lane_grants_and_capture`、`ace-host` 的 `governance` 7 条与 `rust_lowering` 2 条等共 11 条、`ace-source` 的 `packages` 2 条。基面红而本分支绿的 3 条（`bstr_1064_t01_longest_chain_probe`、`sys973_v03_process_spawn_capture_timeout_exit`、`mir_native_rounds_failure_liveness_and_caps`）都在与本计划无关的模块里，对负载敏感。只在本分支上的 39 条全是本计划的新用例，全绿；只在基面上的 1 条是改名的 `catalog_lists_six_fixed_symbols`。PLAN-1150 的 19 条车道用例与 14 条桥用例照常通过。
  - 计数：`ace-av` 1930 条，1915 过、15 红（基面 1902 条，17 红）；`ace-facade` 122 条，121 过、1 红（基面 114/1）；`ace-source` 1172 条，1170 过、2 红（基面 1170/2）；`ace-host` 145 条，134 过、11 红（基面 133/12）。准备：本分支 `ace-av` 498s、其余三组 39s；基面 `ace-av` 656s、其余 68s（与别的会话并发，`-j 4`）。运行：73s、146s、113s、150s。新用例最长 7.69s（`a_list_past_the_element_limit_never_reaches_the_save`：七万次 `push` 加七万元素的字面量），其余都在 0.3s 以内。
  - 跑法上的两个事实，留给后来的人：其一，`ace-av` 要单独准备与运行——四组一起准备时，后面的组重编了 `av-worker.exe`，第一组的工具回执就对不上，驱动以 `PREPARATION_REQUIRED` 拒绝整次运行；其二，同一工作树上不能同时跑两份固定组脚本，它们会互相还原工作树、互相删证据（这次踩过，废了两轮）。
  - V-09 的仓外消费者：`plan-artifacts/plan-1157/probe`（`Cargo.toml` 只依赖 `auto-lang-core` 与 `auto-lang-ace-host` 两个 path 依赖，指向本工作树）。返修之前的运行 `t04-probe-run.log`（02:07，冷构建 172s，54 腿；两次返修之后没有重建探针，函数值那条反例的消息还是返修前的 `takes a value, not a function`，其余两条反例与正例不受返修影响——第三轮评审 R-26 指出；函数值的现行消息由仓内的车道与桥用例钉住）：同一宿主上先保存后读取、跨多次 `run_shell_script` 调用（L1 保存整数、布尔、浮点、两种文本、列表与记录；L2 取回得 `5 true 7.5 你好 6 8`、`a.txt:b.txt 7`、`3`），三个反例各得具名诊断（不实现 `save`/`load` 的宿主：`shell.failed: state carry is not supported by this host`；`char`：`cannot serialize char`；函数值：`bind/source.shell-host-argument`）。桥用例 `v03_v04_state_crosses_three_runs_through_the_public_entry` 是同一件事在仓内的三次提交。探针的构建产物已删除以腾出磁盘，探针源码与四轮日志保留。
  - SD-01 与 SD-02 已落到 `m2-host.md`（另起 PLAN-1157 小节，改 PLAN-1150 边界的最后一条）与 `m2-os-apps.md`（984/SHELL 一段）。
- [x] T-05 独立复审
  - owner_stage: review。基于冻结提交重放 V-01～V-13，核对 AC-01～05 与 SD-01、SD-02，确认没有指令形状的改动。兑现 AC-06。
  - 第一轮（对 `ce133fd9a`）`needs_fix`，第二轮（对 `f7782d67e`）`needs_fix`，两轮的发现与两次返修见 §9。第三轮到第六轮（`b6790b4f0`、`0f0d820f2`、`3f2d7f0bd`、`e8a2168fd`）都是 `needs_fix`，发现与返修见 §9。**2026-11-29 第七轮 `pass`**（对 `ccd8ea8f7`，绑定 `plan_revision: 9`；报告 `plan-artifacts/plan-1157/review-7/review-report.md`）：六个套件在尖端整跑（车道 32/32、av-core 单元 19/19、目录 5/5、桥 16/16，PLAN-1150 的 19 例车道与 14 例桥照常），603 腿仓外探针与第六轮零差异，规范 PLAN-1157 节与计划 §4、§5、§10 里每一句可核对的话都有探针支持、没有一句相反，R-36～R-38 关闭，diff 仍只在本计划的 11 个文件里、没有指令形状的改动；R-39（备注）是本记录本身——状态与复选框由 T-06 更新。固定组的证据它判定足以过评审门（产品代码自 `f08ea5633` 起没动，改动过的两个用例文件它在尖端整跑），合并结果上的重跑仍归 T-06。兑现 AC-06。
- [x] T-06 合入与交接
  - owner_stage: merge。规范落盘，按 `AGENTS.md` §5 合入 master，wt-guard 后清树，向 auto-shell PLAN-084 交付提交号、接口说明与嵌入宿主的四条约束。兑现 AC-07。
  - 2026-11-29 完成。交付提交 `5d72517f3`（快进合入，无合并提交）；规范落盘并核对哈希；本文件移入 `archive/`，指向它的链接已改到归档路径（本文件 2 处、`m2-host.md` 2 处、`m2-os-apps.md` 1 处、Design 62 四处）；工作树与分支的清理见 §9 末尾的收据。
  - **交接给 auto-shell PLAN-084**（T-03 据此实现交互会话）：
    - 入口不变：`auto_lang_ace_host::shell_bridge::run_shell_script(&AceRequest, &mut dyn ShellHost) -> AceRunReport`；`AceRequest.cancel: Option<&AtomicBool>` 是运行中取消的标志（调度器在计算之间与回调返回之后轮询；回调在途时不打断，打断子进程是宿主的事）。
    - `ShellHost` 加两个带默认实现的方法：`save(key: &str, value: StateValue) -> Result<(), ShellHostError>` 与 `load(key: &str) -> Result<String, ShellHostError>`；`StateValue { Text(String), Int(i32), Bool(bool), Float(f64), Records(String) }`，`NO_STATE_CARRY` 是默认拒绝的文本。不携带状态的宿主不用改（默认 `ShellHostError::Failed(NO_STATE_CARRY)`，经桥是 `run/av.error` 加 `shell.failed: state carry is not supported by this host`）。
    - 脚本侧六个内建（`shell.host/1`）：`state_save(key, value)`、`state_load(key)`、`state_load_int`、`state_load_text`、`state_load_bool`、`state_load_float`。可携带的值域、拒绝与上限见 m2-host.md 的 PLAN-1157 节。
    - 四条嵌入约束（§5.4）：函数声明经前导源码还原；类型里有不可携带叶子的绑定不能保存；前导变量与同名 `fn` 冲突时去掉绑定；同一作用域重新声明变量合法且看得到先前绑定。
    - 已登记的债务（KNOWN-DEBT-AND-RISKS）：D-1157-01（`bstr_1064` 的墙钟断言）、D-1157-02（`Dyn` 元素容器里的 `i64` 读回变宽）、D-1157-03（嵌套字面量 194 层中止进程）。

## 9. 复审记录

- 2026-11-29，`stage: new | plan_id: PLAN-1157 | plan_revision: 1 → 2 | outcome: needs_fix → pass | next: work/T-01`。独立评审（独立上下文，只读，对 `d154bc6b5` 读源码，未构建未运行）对第 1 版给出十条发现；处置如下，每条都以 T-01 探针或落地用例的实测为据。
  - 成立并已改（阻断三条）：R-01 保存侧没有节点预算，`stringify` 只有深度上限，第 1 版的 V-06 第二腿与 §5.2 的说法是错的——改为保存侧的两种上限，并把 `TableEntries`、`ListElems` 两种到不了保存的上限写成用例；R-02 序列化器没有 `F32` 分支，含浮点的容器保存不了——补上这一个分支，`json_value.rs` 进 §3 与 T-02，新增 V-12；R-03「放行任何类型」不成立，函数与闭包在校验期被拒且没有跨度——§5.1 写明可擦除的值域，解析器对函数值具名拒绝，V-01 加变体。
  - 成立并已改（该修）：R-04 第 1 版把降级门写成待核实项并留了「五个保存重载」的退路——实测不需要动任何一道门，退路删去；R-06 `load` 的 JSON 写法与 `state_load_float` 对 `2` 的取舍没写——§5.2 与 §5.4 写明，V-04 加腿；R-07 §3 写了不存在的 `av/src/av.rs`、V-10 漏了 `ace-host`、`m2-os-apps.md` 会留下过期的「留待阶段 2」、SD-01 没点名要改的行——逐一改正，新增 SD-02；R-08 V-02 的计数、分流说法的自相矛盾（按运行期形状，从动态值里取出的标量成员也是标量）、V-03 的预期写成确切的 console 字节；R-09 V-05 的结局形态钉成 `run/av.error` 加消息前缀，并说明车道层没有前缀的原因；R-10 T-03 只认领 AC-05、§5.3 把六个内建说成两个、目录单元用例的名字——改正。
  - 实测不成立：R-05 说宿主追加的保存尾巴会让裸表达式结尾的提交编译失败。探针 T1 与 T4（裸表达式语句后面接 `state_save(..)`、接 `print`）都是 `Success`。把实测写进 §4 与 §5.4 的第四条约束，不加用例。
  - 评审对 (a)～(h) 的回答都与实测一致：没有门需要放开，也不授予 `json.value/1`；`Unit` 作为语句的结果可用；准入不会拒绝新的类型臂；执行器能在擦除后的值里分辨运行期形状；`copy_age_record_element` 在这条车道上不需要（`coll.age_package` 为假）；`HostCall` 与 MIR/ABC 没有改动。
  - 评审未核对、由 T-01 补上的：`recs[0]` 在普通 profile 下是不是视图（实测 `rows[0]` 是动态值，保存成它的 JSON）；`Unit` 作为值实参（实测得 `source.shell-host-argument`）。
  - 第 2 版相对第 1 版的合同变化：§1、§3、§4、§5.1、§5.2、§5.4、§5.5、规范增量、§6（新增 V-11、V-12，改 V-01～V-06、V-09、V-10）、§7、§8、§10。目标与验收阈值不变。
  - 第 2 版在起草阶段没有再做一轮独立评审：上面的处置以探针与用例的实测为据，T-05 的终审重放全部用例并核对 SD-01、SD-02。
- 2026-11-29，`stage: work | plan_id: PLAN-1157 | plan_revision: 2 → 3 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1157/auto-lang | branch: plan-1157-dev | base_commit: 24ab823a1 | work_commit: f550b7255 | tasks: T-01, T-02, T-03, T-04 完成 | next: review/T-05`。
  - 第 3 版只改一处事实：评审 R-07 说 `ace-host`「经 `conformance.rs` 重放车道用例」，第 2 版照单收下了；T-04 实测不成立——`ace-host` 跑的是 `ace-conformance` 自己的套件（145 条，两边相同），不含 `plan1150` 与 `plan1157` 的用例。它是不起作用的对照组之外的回归对照：与本计划共享同一批工具。SD-01 的描述、V-10 的行与规范里的永久验证行都已改正。目标、验收与任务不变。
  - 工作阶段的验收结果：AC-01～05 由工作树内的用例兑现（车道 22 例、单元 19 例、桥 8 例、仓外消费者），V-10 的逐用例对照见 T-04 记录；SD-01、SD-02 已落盘，待 T-05 核对。未兑现：AC-06（评审）、AC-07（合入）。
- 2026-11-29，`stage: review | PLAN-1157:r3 | reviewed_commit: ce133fd9a | outcome: needs_fix | next: work/T-02（返修 1）`。独立复审（独立上下文；报告 `plan-artifacts/plan-1157/review/review-report.md`）重放了 V-01～V-12 并另写了仓外探针（只经两个公开 crate，`review/harness.rs`）：全部用例都绿，固定组逐用例零变化由它独立重算，diff 只在本计划的文件里，没有指令形状的改动；但两条阻断、四条该修、四条备注。处置如下，每条都以复审批评里的实测或返修后的用例为据。
  - 成立并已改（阻断）：R-01 V-06 的两腿保存侧先耗尽燃料（`InstrSteps`），到不了保存，用例却断言「任意 `Resource`」，所以绿着而没有证明任何事；规范里「用循环翻倍构造的文本可以」是错的。返修：两腿在 800 万步的指令预算下运行并断言 `DynTypeNodes`，同样的两个脚本在缺省预算下另有一条 `InstrSteps` 的断言，宿主都没被调用；单元层补上 JSON 路径的预算检查（恰好 1 MiB 可以，多 1 字节拒绝）。R-02 变体列在可擦除的值域里，但序列化器没有它的分支，保存一律失败。返修：值域、§10 与规范都把变体挪到 `char` 旁边，加车道用例（`enum` 的臂、`Some(1)`、`None`）。
  - 成立并已改（该修）：R-03 装在列表里的函数逃过了解析处的具名拒绝，落到校验器（有 MIR 的位置，没有源码跨度）。返修：解析器按实参的类型递归判断（列表、元组、对象、变体载荷），车道与桥各加一例；§5.4 的第一条约束改成「类型里含函数的绑定」。R-04 读取侧的上限在规范里缺失或有错：129 层以上的合法 JSON 得具名失败（擦除只接纳 128 层），约 57,000 个整数的列表得 `SlotBytes`，`1e39` 读成无穷。返修：前两条写进规范并加车道用例（V-13），超范围的数改为具名拒绝 `… is not a finite number`（执行器单元、车道、桥各一例）。R-05 车道文件留了一个未用的 `CancelFlag` 导入，与「零警告」的记录不符——去掉，记录改正。R-06 记录与规范引证了并不存在的车道重入用例；宿主在 `save` 里置位取消、`save`/`load` 的 panic 安全两条行为成立但没有用例。返修：记录与引证改正，两条用例补上。
  - 备注四条：R-07 `From<av-core 的 StateValue>` 是唯一公开点名内部 crate 的项——改成私有的 `from_inner`；R-08 `m2-os-apps` 的链接只指到 PLAN-1150 的小节、PLAN-1157 的标题前缺一个空行——都已改；R-09 元组能携带但没列、`F64` 没有仓内用例、`F32` 到宿主是展宽后的值——写进规范并加用例，200 层嵌套的字面量让前端线程溢出一事是 PLAN-1150 已登记的性质，写进边界；R-10 探针的腿不是 V-09 的三次提交序列，V-09 的确切预期靠桥用例——T-04 记录本来就这么写的，不变。
- 2026-11-29，`stage: work | PLAN-1157:r4 | outcome: pass | work_commit: 949d19407 | tasks: T-02、T-03 返修 1 | next: review/T-05（第二轮）`。
  - 返修 1 的改动：`resolve.rs` 的调用点按实参类型递归拒绝函数（`vt_holds_function`：列表、元组、对象、变体载荷）；`shell_host.rs` 的 `state_load_float` 对非有限值具名拒绝；`shell_bridge.rs` 的转换改成私有的 `StateValue::from_inner`；车道文件去掉未用的导入。用例：车道 28 例（新增 6 条：变体、含函数的容器、超范围的数、读取侧的深度与槽位上限、`double`/元组/记录/`nil`、宿主在 `save` 里置位取消；合计 4.19s，`r1-lane-3.log`），av-core 单元 17 例（新增 3 条：超范围的数、序列化的文本预算、panic 的 `save`/`load`；`r1-avcore-1.log`），桥 10 例（新增 2 条：含函数的容器的源码诊断、超范围的数；`r1-bridge-1.log`），目录单元 5 例不变；PLAN-1150 的 19 例车道用例与 14 例桥用例照常通过。本计划自己的文件里零编译器警告（`auto-lang-ace-host` 库的那一条在 `c_transpile.rs`，基面上就有）。
  - 被返修改写的预期：V-06 保存侧两腿在缺省预算下的结局是 `InstrSteps`，不是 `DynTypeNodes`；提高预算后才是 `DynTypeNodes`。
  - 固定组在返修后的尖端 `fd7f1cab4` 上重跑（`t04-groups.log`，对照输出 `t04-compare-r1.txt`）：`ace-av` 1939 条，1924 过、15 红；`ace-facade` 124 条，123 过、1 红；`ace-source` 1172 条，1170 过、2 红；`ace-host` 145 条，133 过、12 红。本分支上的 50 条新用例条目全绿。**本分支红而基面绿的 1 条**：`ace-conformance` 的 `native_lifecycle::r3_parent_io_lifecycle_overcap_and_deadline`，断言是「工作进程必须在上限处被回收，不能等它 1200ms 的滞留（实测 782ms）」——一条墙钟计时断言，在四组并发的机器负载下跑了 3.2s；它的模块不在本计划的 diff 里，上一轮同分支上是绿的，在尖端上隔离重放 5 次全过（0.94～1.25s，`r1-replay-lifecycle-full-{1..5}.log`）。归为负载，不是本计划引入的回归。基面红而本分支绿的仍是那 3 条。
  - 新用例里最慢的一条（`a_list_past_the_element_limit_never_reaches_the_save`）在负载下到了 8.96s，离 10s 的线太近：七万元素的字面量腿改成两万三千个元素（69,000 个表项，同样超过 65,536），3.24s（`r1-list-timing-{before,after}.log`）。这是返修之后唯一再动过的用例，合入前的合并结果门禁会再跑一遍固定组。
  - 第 4 版相对第 3 版的合同变化：§4（T-01 核实表加四行）、§5.1（值域与函数的拒绝）、§5.2（保存侧与读取侧的上限、非有限值、取消与 panic）、§5.4（约束一）、§5.5（第五类错误实现）、SD-01 的描述、§6（V-01、V-04、V-06、V-07、V-12 改写，新增 V-13）、§7（AC-01～03、05、06）、§10。目标与验收阈值不变；AC 的措辞更严了，没有放宽。
- 2026-11-29，`stage: review | PLAN-1157:r4 | reviewed_commit: f7782d67e | outcome: needs_fix | next: work/T-02（返修 2）`。第二轮独立复审（独立上下文；报告 `plan-artifacts/plan-1157/review-2/review-report.md`）重放了 V-01～V-13 并另写了两套仓外探针（公开桥与车道层）：十三条用例都按规格通过，AC-01/03/04/05 如文成立，diff 只在本计划的文件里、没有指令形状的改动，第一轮十条里九条关闭；没有阻断项，四条该修、六条备注。它独立接受了那条负载敏感红的归类（隔离重放 8/8 过；80 路并发时 160 次里 75 次红，几乎都在 `wall < 700` 那条断言上）。处置如下。
  - 成立并已改（该修）：R-11 第 4 版说保存侧的文本上限在缺省预算下到不了，只对脚本自己拼出来的值成立；宿主读回的值会被 json 原语按位置重新写出（`1e-300` 是 302 字节），3,461 个就超限。返修：§5.2 与规范改成按值的来历分述，桥加一例（3,460 个可以保存，3,461 个 `DynTypeNodes`，都在缺省预算下）。R-12 第 4 版只拒绝函数，窄整数（`u8`、`i8`、`u32`）仍落到校验器且没有跨度；`i64`、`u64` 在这条车道上造得出来，`i64` 还以裸文本 `7` 到达宿主。返修：解析器按「可携带的叶子」判断整个实参类型（函数、窄整数、64 位整数、任务句柄，任意深度，递归类型有防护），车道与桥补 `1u8`、`[1u8]`、`1i8`、`1u32`、`1u64`、`7i64` 与带 `u8` 字段的记录；§5.1、§10 与规范改正。R-13 `5.0 % 0.0` 得 `NaN` 而不陷阱，保存成 `[NaN]` 这样的文本并报告成功，读回时被拒。返修：不是有限值的数（裸着或在容器里）在保存处具名拒绝，宿主没被调用；规范与 AC-02 写明交到宿主的一定是合法 JSON。R-14 宿主用 `\u` 代理对转义写非 BMP 文本时读回两个替换字符。返修：写进规范边界与桥的文档，加车道用例钉住现状，路由给 `json.value/1` 的属主。
  - 备注（R-15～R-20）：擦除深度是 127 层嵌套（值树高 128）、活槽位边界是 52,426 个整数而不是「约 57,000」、列表字面量的边界约 21,841 个元素——都改成实测的边界；`state_load_int` 也拒绝 `2.0` 与 `1e2`、`state_load_float` 把 `1e-50` 读成 `0`——措辞补全；保存侧的深度上限任何预算下都到不了（擦除白名单先在第 256 层拒绝）——写明；仓内对「容器里的函数」只用列表验证——车道与桥都补了元组与变体载荷两腿（以及列表的列表）；那条负载敏感的用例建议路由给它的属主——记入 §10。
- 2026-11-29，`stage: work | PLAN-1157:r5 | outcome: pass | work_commit: 5ed72d4db | tasks: T-02、T-03 返修 2 | next: review/T-05（第三轮）`。
  - 返修 2 的改动：`resolve.rs` 的 `uncarried_leaf` 取代只查函数的判断（叶子白名单：`int`、`bool`、`float`、`double`、`char`、两种文本值、`nil`、`Dyn`；列表、元组、对象、变体、记录递归，带已访问集），消息改成 `cannot carry a value of type <实参类型> (<叶子>) : …`；`shell_host.rs` 的 `state_value` 对非有限的 `F32`/`F64` 具名拒绝，对序列化后的 JSON 文本做一次字符串外扫描，找出 `NaN`、`inf`；`shell_bridge.rs` 只改文档。用例：车道 31 例（`a_container_holding_a_function…` 扩成四腿；新增 `integers_other_than_int…`、`a_number_that_is_not_finite…`、`surrogate_escapes…`；合计 2.02s，`r2-lane-2.log`），av-core 单元 17 例不变（`r2-avcore-1.log`），桥 13 例（新增 `an_integer_other_than_int…`、`a_resaved_host_value_can_exceed_the_save_budget…`、`a_number_that_is_not_finite…`；`r2-bridge-1.log`），目录单元 5 例不变；PLAN-1150 的 19 例车道用例与 14 例桥用例照常通过。本计划自己的文件里零编译器警告。
  - 被返修改写的预期：直接函数值的诊断从 `takes a value, not a function` 变成 `cannot carry a value of type …`；`3.4028235e38` 这样的指数字面量在前端要浮点后缀，溢出改用循环乘法构造。
  - 第 5 版相对第 4 版的合同变化：§4（T-01 核实表加一行）、§5.1（可携带的值域）、§5.2（保存与读取的上限、非有限值、代理对）、§5.4（约束一）、§5.5（第七类错误实现）、SD-01 的描述、§6（V-01、V-04、V-06、V-12、V-13）、§7（AC-01、AC-02）、§10。目标与验收阈值不变；措辞更严，没有放宽。
  - 固定组在返修 2 的尖端 `073255276` 上重跑（`t04-groups.log`，对照输出 `t04-compare-r2.txt`）：`ace-av` 1942 条，1927 过、15 红；`ace-facade` 127 条，126 过、1 红；`ace-source` 1172 条，1170 过、2 红；`ace-host` 145 条，134 过、11 红。**本分支红而基面绿的用例为 0**；56 条新用例条目全绿，最慢 3.75s；两边都红的仍是那 29 条基线既有红；上一轮那条负载敏感的用例这一轮是绿的。准备 943s 与 241s，运行 82s 与 143s（与别的会话并发，`-j 4`）。
- 2026-11-29，`stage: review | PLAN-1157:r5 | reviewed_commit: b6790b4f0 | outcome: needs_fix | next: work/T-02（返修 3）`。第三轮独立复审（独立上下文；报告 `plan-artifacts/plan-1157/review-3/review-report.md`）重放了 V-01～V-13（车道 31/31、单元 18/18、目录 5/5、桥 13/13，另有 413 腿仓外桥探针与 17 腿车道探针）：十三条都按规格通过，AC-01～05 如文成立，第二轮十条全部关闭，固定组由它独立重算与记录一致，diff 只在本计划的文件里、没有指令形状的改动；没有阻断项，两条该修、四条备注。处置如下。
  - 成立并已改（该修）：R-21 `Dyn` 元素的容器（对象字面量、混合列表 `[1, 7i64]`）的类型里没有叶子可查，第 5 版「其他整数类型在调用处被拒」说得太宽：`i64` 作为 JSON 数字携带（`[1,7]`；超出 32 位读回是双精度，`rows[1] + 0` 得 `DynTypeMismatch`），`u64` 在保存处被拒（`cannot serialize u64`），窄整数由校验器在字面量的擦除处拒绝。返修：不改设计（在保存处拒绝 `i64` 要动序列化器的 `I64` 臂，属 `json.value/1`），§4、§5.1、§5.2、§6、§7、§10 与规范按实测写明；诊断的原因文案分三类（函数、`int` 之外的整数、其余叶子）；车道加 `integers_inside_a_dynamic_element_container_reach_the_save`（携带、两种读回、`u64`、窄整数五腿），桥加 `a_64_bit_integer_inside_a_dynamic_element_container_reaches_the_save`（四腿）。R-22 第 5 版说脚本自己拼出来的值到不了保存侧的文本预算，只对文本成立：数字从二进制值重新写出，不按长度计步，脚本自己算的 `double`（300 次除法，318 个字符）放进列表字面量，3,290 个就在缺省预算下超限。返修：规范与 §4、§5.2、§10 改成按字节的产生方式分类；桥加 `a_script_built_list_of_long_spelled_numbers_reaches_the_save_budget`（3,280 个 1,046,321 字节可以保存，3,290 个 `DynTypeNodes`，宿主零调用）。
  - 备注（R-23～R-26）：借用来的文本元素直接作实参得 `verify/verify.view-escape`、与绑定期被拒是同一条规则——写进规范与 §10；「少一个绑定就多读两个」随绑定的大小而变、「两种保存侧的拒绝」读成两种上限是错的、§5.5 还写着「含函数即拒绝」、`ask` 的 future 与任务句柄同样被拒而原因文案不对——措辞与文案都改；车道文件里一腿跑过即跳过（断言不到任何东西）、`holds_not_finite_number` 没有自己的单元——去掉死腿，加单元 `a_non_finite_number_is_found_only_outside_strings`；V-09 的仓外证据 `t04-probe-run.log` 早于两次返修——T-04 记录据实改写。
- 2026-11-29，`stage: work | PLAN-1157:r6 | outcome: pass | work_commit: 118a69d70 | tasks: T-02、T-03 返修 3 | next: review/T-05（第四轮）`。
  - 返修 3 的改动：`resolve.rs` 调用点诊断的原因文案分三类（函数、`int` 之外的整数、其余叶子——任务句柄与 future 不再读成 `only int has a typed read`）；`shell_host.rs` 只加单元；车道与桥加三条用例。用例：车道 32 例（合计 3.17s，`repair-3/suites.log`），av-core 单元 19 例（新增 `a_non_finite_number_is_found_only_outside_strings`），桥 15 例（新增两条），目录单元 5 例不变；PLAN-1150 的 19 例车道用例与 14 例桥用例照常通过。本计划自己的文件里零编译器警告。
  - 第 6 版相对第 5 版的合同变化：§4（T-01 核实表加一行、保存侧上限一行改写）、§5.1（值域：类型化容器与 `Dyn` 元素容器分述、原因文案三类、借用元素）、§5.2（文本上限按字节的产生方式）、§5.5、SD-01 的描述、§6（V-01、V-06）、§7（AC-01、AC-02 各加一个限定与一条钉住的行为）、§8、§10。目标与验收阈值不变；没有放宽。
  - 固定组在返修 3 的尖端 `f08ea5633` 上重跑（`t04-groups.log`，对照输出 `t04-compare-r3.txt`）：`ace-av` 1944 条，1928 过、16 红；`ace-facade` 129 条，128 过、1 红；`ace-source` 1172 条，1170 过、2 红；`ace-host` 145 条，134 过、11 红。60 条新用例条目全绿，最慢 3.90s；两边都红的仍是那 29 条基线既有红；基面红而本分支绿的仍是那 3 条。**本分支红而基面绿的 1 条**：`bstr_1064::bstr_1064_v01_large_64k_a2r`，断言是「A2R 64KB 测试不超过 10s」（实测 32.4s）——一条墙钟断言，模块是 `bstr_1064`，不在本计划的 diff 里；基面上 6.76s，上一轮尖端上 4.05s。隔离重放：尖端上先 2/5 过（3.8s、6.2s 过，10.4～11.9s 红，紧接在固定组之后跑，`repair-3/replay-bstr-v01-64k.log`），随后同一尖端 5/5 过（1.6～1.8s，`…-on-f08ea5633-b.log`），返修前的 `b6790b4f0` 上 5/5 过（1.7～2.5s，`…-on-b6790b4f0.log`）——快慢只随时间变，不随提交变，归为机器负载；它与第二轮已归为负载的 `bstr_1064_t01_longest_chain_probe` 同模块，都是墙钟断言，一并记入 §10。准备 662s 与 64s，运行 144s 与 167s（与别的会话并发，`-j 4`）。
- 2026-11-29，`stage: review | PLAN-1157:r6 | reviewed_commit: 0f0d820f2 | outcome: needs_fix | next: work/T-03（返修 4）`。第四轮独立复审（独立上下文；报告 `plan-artifacts/plan-1157/review-4/review-report.md`）重放了 V-01～V-13（车道 32/32、单元 19/19、目录 5/5、桥 15/15，另有 495 腿仓外桥探针与 18 腿车道探针）：十三条都按规格通过，第三轮 R-21～R-26 全部关闭，四条新用例都是错误实现过不了的真言；它把 `bstr_1064_v01_large_64k_a2r` 的红独立判为负载（隔离 8/8 过 1.9～2.5s；16 路并发 16/16 过 7.7～9.1s；48 路并发 0/48 过 15～41s）。没有阻断项，一条该修、两条备注。处置如下。
  - 成立并已改（该修）：R-27 第 6 版说「文本按字节计步，到不了」，对裸文本与拼接出来的文本成立，对装在容器里的文本不成立：保存量的是 JSON 文本，转义字符每个 2 或 6 字节（对象字面量里 524,285 个换行就超限，524,284 个恰好 1,048,576 字节；174,762 个控制字符超限），`system()` 交回的文本字节不按长度计步（30 万行装进对象字面量，一次 `run` 之后就超限）。返修：规范上限行与 §4、§5.2、§10 改成「没按步付过钱的字节都可能把它推过线」的三个来源；桥加 `escaped_and_host_text_reach_the_save_budget_inside_a_container`（宿主 `run` 交回 30 万行：装进对象字面量 `DynTypeNodes` 且宿主只有一次 `run`，裸着保存成功；524,284 个换行恰好 1,048,576 字节、524,285 个超限）。
  - 备注（R-28、R-29）：车道用例只断言了没有 `state_save` 的 `[1, 1u8]`、「函数带跨度」没有用例——车道加两腿（带调用的 `[1, 1u8]`；`{"f": double}` 与 `[1, 2, double]` 得 `dyn-cast`），桥的 64 位整数用例加两腿（跨度逐字覆盖 `double`）；§5.2 漏了 `u64` 的保存处拒绝、「JSON 数」应为「JSON 数字」——改正。
- 2026-11-29，`stage: work | PLAN-1157:r7 | outcome: pass | work_commit: 1d63bb577 | tasks: T-03 返修 4 | next: review/T-05（第五轮）`。
  - 返修 4 的改动只在用例与文档：产品代码自 `118a69d70` 起没有再动。用例：车道 32 例不变（`integers_inside_a_dynamic_element_container_reach_the_save` 加四腿；合计 3.38s，`repair-4/suites.log`），桥 16 例（新增 `escaped_and_host_text_reach_the_save_budget_inside_a_container`，单跑 0.40s；64 位整数用例加两腿），av-core 单元 19 例与目录单元 5 例不变；PLAN-1150 的 19 例车道用例与 14 例桥用例照常通过。固定组不再为返修 4 单独重跑：产品代码与 `f08ea5633` 上那一轮逐字相同，新增的只是一个桥用例与车道用例里的腿，合并结果上的固定组在 T-06 跑。
  - 第 7 版相对第 6 版的合同变化：§4（T-01 核实表加一行、保存侧上限一行改写）、§5.2（三个来源、`u64`）、「JSON 数字」的措辞、§6（V-01、V-06）、§8、§10。目标与验收阈值不变；没有放宽。
- 2026-11-29，`stage: review | PLAN-1157:r7 | reviewed_commit: 3f2d7f0bd | outcome: needs_fix | next: work/T-03（返修 5）`。第五轮独立复审（独立上下文；报告 `plan-artifacts/plan-1157/review-5/review-report.md`）重放了 V-01～V-13（车道 32/32、单元 19/19、目录 5/5、桥 16/16，510 腿仓外探针零差异），并把规范 PLAN-1157 节与计划 §4、§5 里每一句上限与拒绝的话逐句配上探针（报告里 53 行的表）：全部成立，只剩一句五个字的摘要短语与探针相反；固定组的证据它判定足以过评审门（产品代码自 `f08ea5633` 起没动，它把两个改动过的用例文件在尖端整跑了一遍），合并结果上的重跑仍归 T-06。处置如下。
  - 成立并已改（该修）：R-30 「三者都是宿主零调用的」对其中两个来源不成立——`system()` 的文本之前有一次 `run`，宿主读回的数字之前有一次 `load` 或 `query`；改成「三者被拒的那次保存都不触达宿主」。
  - 备注（R-31～R-35）：`system()` 的字节不按长度计步但调用本身也计步——措辞改（第 8 版写的「约 30 步」在第六轮被 R-37 否定，第 9 版改为「约 14 步，与交回的字节数无关」）；`state_load_text` 读回的文本是同一来源的另一种拼法——写明；DEL（U+007F）也是 6 字节——写明；「255 层的列表字面量能保存」只在 32 MiB 的前端栈上成立，公开桥缺省的 16 MiB 上 194 层起进程先中止——上限行与边界加条件；`TaskRef` 与 `Deferred` 同样被拒（按代码读出）——值域行写明。
- 2026-11-29，`stage: work | PLAN-1157:r8 | outcome: pass | work_commit: 9e78e6109 | tasks: T-03 返修 5（只改文档） | next: review/T-05（第六轮）`。
  - 返修 5 只改规范与计划的措辞：产品代码与用例自 `1d63bb577` 起没有再动，套件结果同上一条收据。
  - 第 8 版相对第 7 版的合同变化：§4、§5.1（值域行的 future 清单）、§5.2（三个来源的措辞、深度的前端栈条件）、§8、§10。目标与验收阈值不变；没有放宽。
- 2026-11-29，`stage: review | PLAN-1157:r8 | reviewed_commit: e8a2168fd | outcome: needs_fix | next: work/T-03（返修 6）`。第六轮独立复审（独立上下文；报告 `plan-artifacts/plan-1157/review-6/review-report.md`）在尖端上把六个套件整跑一遍（车道 32/32、单元 19/19、目录 5/5、桥 16/16，510 腿仓外探针零差异），R-30、R-32～R-35 关闭，53 句上限与拒绝的话没有一句与探针相反；第 8 版新写的两句旁白被探针否定，另一个数字读起来像边界而不是。处置如下。
  - 成立并已改（该修）：R-36 「后两种是按代码读出的」按字面指的是 `ask` 的 future 与 `Deferred`，而 `ask` 的 future 有语法能造出（探针造出来并被具名拒绝）；只按代码读出的是 `TaskRef` 与 `Deferred`——改成「其中 `TaskRef` 与 `Deferred` 两种」。R-37 「`system()` 调用本身约 30 步」不对：一次调用的脚本是 15 步，之后每多一次调用加 14 步，与交回的字节数无关——改成「约 14 步，与交回的字节数无关」。
  - 备注（R-38）：「2 MiB 与 8 MiB 上 100 层起」为真但不是边界，边界是 22 层与 96 层——改成边界值。
- 2026-11-29，`stage: work | PLAN-1157:r9 | outcome: pass | work_commit: cd7447f14 | tasks: T-03 返修 6（只改文档） | next: review/T-05（第七轮）`。
  - 返修 6 只改三个短语：产品代码与用例自 `1d63bb577` 起没有再动。第 9 版相对第 8 版的合同变化：§5.1（值域行的旁白）、§8、§9、§10。目标与验收阈值不变。
- 2026-11-29，`stage: review | PLAN-1157:r9 | reviewed_commit: ccd8ea8f7 | outcome: pass | next: merge/T-06`。第七轮独立复审（独立上下文；报告 `plan-artifacts/plan-1157/review-7/review-report.md`）：十三条用例在尖端上按规格通过（六个套件整跑，603 腿探针与第六轮零差异），AC-01～05 成立，R-36～R-38 关闭，53 句上限与拒绝的话与另外探过的句子（嵌入宿主的四条约束、§4 的背景事实、§10 的旁证观察、公开桥的表面）全部有探针支持；AC-06 成立：SD-01、SD-02 与实现一致，第五轮起只改文档，没有指令形状的改动。R-39（备注）：计划的状态与 T-05/T-06 复选框由 T-06 更新——本提交把 `status` 改为 `reviewed`、勾上 T-05。固定组：`f08ea5633` 上那一轮足以过评审门，合并结果上的重跑仍是 T-06 的合并门。七轮合计发现 39 条：阻断 4、该修 17、备注 18；每条的处置见上面的收据。
- 2026-11-29，`stage: merge | PLAN-1157:r9 | checkpoints: prepared, landed, canonical_verified | plan_revision: 9 | reviewed_commit: 12fca4cea（评审时的 `ccd8ea8f7`，变基后） | delivery_commit: 5d72517f3（主线尖端，等于计划分支尖端） | landing: ff-only，没有合并提交 | canonical: docs/specs/ace-migration/m2-host.md sha256 25146e945a66ad4f020aa55dd117a4887b6f402933618d2020aad77acace9c2a；docs/specs/ace-migration/m2-os-apps.md sha256 fc3006d56e6bc24f25d2b6e399322b6f2c841d1169e5e000ef7b3a2c63103d2e | next: archive`。
  - `prepared`：评审提交之上只有一个改文档的提交（T-05 记录、`status: reviewed`、KNOWN-DEBT 三条，评审时的 `837b09c94`）。主线在合并期间持续前进，分支变基两次：第一次到 `4db8e34ee`，两处冲突只是上下文（`experimental/ace/crates/av/tests/conformance.rs` 里 PLAN-1153 新登记的两个用例模块、`docs/plans/KNOWN-DEBT-AND-RISKS.md` 末尾的主线新条目），都保留双方，`git range-diff` 20 个提交里 18 个逐字相同、2 个只差上下文行；第二次到 `cd4a5287a`（主线只多一个文档提交），20 个提交逐一相同。旧→落地提交映射：`caab4e59d`→`e3af8b6e1`（T-01/T-02）、`118a69d70`→`ac28c863c`（返修 3 的代码）、`1d63bb577`→`80cb0f7d6`（返修 4 的用例）、`cd7447f14`→`f3e15c96a`（r9 文档）、`ccd8ea8f7`→`12fca4cea`（评审提交）、`837b09c94`→`5d72517f3`（交付）。
  - 合并门（固定组）在第一次变基后的尖端 `92dfe55ed` 与基面 `4db8e34ee` 上各跑一轮（`ace-av` 单独准备与运行，`-j 4`，与别的会话并发；准备 587s 与 77s、656s 与 66s，运行 107s 与 161s、65s 与 135s）：`ace-av` 1957 条，1941 过、16 红（基面 1915 条，1899 过、16 红）；`ace-facade` 130 条，129 过、1 红（基面 114/1）；`ace-source` 1182 条，1180 过、2 红（基面 1180/2）；`ace-host` 145 条，134 过、11 红（基面相同）。61 条新用例条目全绿，最慢 6.58s（`a_list_past_the_element_limit_never_reaches_the_save`，负载下）；两边都红的仍是那 29 条基线既有红。**本分支红而基面绿的 1 条**：`stdlib_sys_973::sys973_v03_process_spawn_capture_timeout_exit`——`Resource { ExecutionWall: platform call exceeded wall budget }`，一条墙钟预算断言，组跑里用了 11.0s（基面 8.5s），模块不在本计划的 diff 里；尖端上隔离重放 5/5 过，4.0s。基面红而本分支绿的 1 条：`kv_zip_1064::v03_zip_negative_corrupt_bomb_and_preserve_av`，同为 `ExecutionWall`。这两条与 `bstr_1064` 的两条一样随负载两边翻，归为负载（D-1157-01 的同类）。第二次变基前后主线只多了一个文档文件的 1 行，代码、工具与配置都没有变，所以这一轮的结论就是合并结果的结论。
  - `landed`：主检出上 `git merge --ff-only plan-1157-dev`。第一次尝试被拒——主线恰好多了一个文档提交，按规程没有改成普通合并，重新变基后再快进；第二次尝试被主检出上另一会话未提交的 `KNOWN-DEBT-AND-RISKS.md` 挡住——把它 stash、快进、再 pop（文件末尾的追加冲突，保留双方），那一处改动原样还给它（34 行，未暂存，与之前相同）。落地的尖端与分支尖端相同，基面是它的祖先。
  - `canonical_verified`：两份规范在主线上的哈希如上（归档提交时的内容）；与评审提交只差指向本计划的链接行（归档把它们改到 `archive/` 路径），落地提交 `5d72517f3` 上两份规范的 sha256 前 16 位分别是 `377c6a5b1c3adbc0` 与 `61680a1b54203480`，与评审提交逐字相同；落地提交上本计划的套件照常：车道 32、PLAN-1150 车道 19、桥 16、PLAN-1150 桥 14（`t06-landed-smoke.log`）。
- 2026-11-29，`stage: merge | PLAN-1157:r9 | checkpoints: archived, cleaned | completion_kind: delivered | delivery_commit: 5d72517f3 | archive: docs/plans/archive/1157-ace-shell-host-state-carry.md | archive_commit: 708e468ce | cleaned: 两个工作树（`lang-1157/auto-lang` 37 GB 构建产物随树删除，`lang-1157/auto-down` 是没有自己提交的伴随树）经 wt-guard 报 clean 后移除，分支 `plan-1157-dev` 与组目录已删，证据范围 `plan-artifacts/plan-1157` 已删，登记表已刷新`。
  - 归档核验：任务 T-01～T-06 六项全部勾选，`current_step` 为 6；本文件在 `archive/` 下，它指向 Design 62 与 PLAN-1150 的链接、`m2-host.md`（2 处）、`m2-os-apps.md`（1 处）与 Design 62（4 处）指向本文件的链接都从各自的真实父目录解析得到；规范里的现行知识仍指向规范，历史条目指向本文件。
  - 证据折入：T-01 机制核实（§4）、T-02～T-04 的用例与固定组记录（§8）、七轮复审的每条发现与处置（§9）、合并的提交映射、固定组数字与哈希（§9）都在本文件里；七份评审报告（`review/`、`review-2/`～`review-7/`）与评审人的探针、各轮 `results.json` 与日志随证据范围删除，不再保留。没有需要保留的未决事项——三条债务已登记在 `KNOWN-DEBT-AND-RISKS.md`（D-1157-01～03），基线的 29 条红与两条随负载翻红的墙钟断言在上面具名。
  - 批量回归的到期检查：本计划编号 1157 不是 10 的倍数，也没有命名的里程碑完成，不触发；下一批归 `cargo t all` 的定期门。

## 10. 待澄清事项

- 类型化读取只建 `I32`、`Str`、`Bool`、`F32` 四种：这条车道的字面量与变量就是这四种（`double` 可以保存，按 `F64` 到宿主，取回经 `state_load_float` 窄成 `F32`）。其他整数类型（`byte`、`uint`、`i64`、`u64`）在这条车道上造得出来，裸着或装在类型化容器里时在调用处被拒：窄整数与 64 位整数都没有类型化读取。装在 `Dyn` 元素的容器里（对象字面量、混合列表）时到得了保存：`i64` 作为 JSON 数字携带，读回在 32 位内是 `int`、超出是双精度（静默变宽，没有诊断）；`u64` 在保存处被拒。要不要在保存处也拒绝 `i64`（序列化器的 `I64` 臂，`json_value.rs`，属 `json.value/1`），或给 64 位整数加读取条目，出现需求时按同一机制加。
- 借用来的文本元素直接作 `state_save` 的实参（`xs[0]`、`xs.get(0)`、循环变量）由校验器以 `verify/verify.view-escape` 拒绝，消息不点名内建；与 `var y = xs[0]` 在绑定期被拒（`bind/source.view-escape`）是同一条车道规则。本计划在规范里写明，不在解析处另加拒绝。
- 嵌套的列表字面量在公开桥缺省的 16 MiB 前端栈上 194 层起让进程栈溢出中止（2 MiB 上 22 层起、8 MiB 上 96 层起；32 MiB 上 255 层仍能保存），所以经公开入口序列化的深度上限与擦除白名单的拒绝都到不了。这是 PLAN-1150 已登记的前端递归性质，本计划只在规范里写明，建议路由给前端。
- `char` 与变体能擦除但序列化器不接受，保存它们是运行期的具名失败。它们是 json 值域之外的类型，本计划不为它们加条目；变体要不要进 JSON 值域（按载荷形状）是序列化器的决定，建议路由给 `json.value/1` 的属主。
- 类型化列表与名义记录保存后以 JSON 文本到达宿主，取回只能是 `state_load` 的动态值：整数元素可做动态算术，浮点元素不能，`.len()`、`.to_str()`、`print` 都不可用。恢复原类型需要宿主按源码还原，属嵌入宿主。
- 动态浮点没有算术（`DynTypeMismatch`），`shell_query` 交回的浮点字段也一样。这是动态值车道既有的性质，本计划不扩展，建议路由给动态值车道的属主。
- 保存侧的文本上限对拼接出来的文本在缺省预算下到不了；装在容器里的转义字符、`system()` 交回的文本和数字到得了（§5.2 的三个来源）。把数字按位置写出（`1e-300` 占 302 字节）是 `json.value/1` 序列化器的既有性质，本计划不改它，建议路由给它的属主。读取侧的擦除深度上限（127 层嵌套）来自 PLAN-824 的值擦除，比 json 解析器自己的 256 层更紧，这两处上限不一致是既有的性质，本计划只在规范里写明。
- `\u` 转义的代理对在 `json.value/1` 的解析器里不配对（读回替换字符，PLAN-117 的边界）。本计划只在规范与桥的文档里写明、用例钉住现状；修解析器属它的属主。
- `ace-conformance` 的 `native_lifecycle::r3_parent_io_lifecycle_overcap_and_deadline` 是一条墙钟断言（`wall < 700`），在机器负载下会红（第二轮评审：隔离 8/8 过，80 路并发 160 次里 75 次红）。与本计划无关，建议路由给它的属主。
- `ace-av` 的 `bstr_1064` 模块有两条墙钟断言在机器负载下会红：`bstr_1064_t01_longest_chain_probe`（基面红、本分支绿，三轮都是）与 `bstr_1064_v01_large_64k_a2r`（第三轮返修后的固定组里红了一次，隔离重放 1.6～1.8s 过）。都不在本计划的 diff 里，建议路由给它的属主。
- 评审顺带观察到（与本计划无关）：单独一句 `var s = Some("x")` 在校验期失败（`mir.type.variant-payload`，没有跨度）；`Dyn` 在循环里再包过 126 层后以 `ace.executor/infra: … dyn-depth` 失败，有无 `state_save` 都一样；`var xs = [nil, nil]` 自身过不了校验（`mir.type.list-elem`，没有跨度）。建议路由给各自的属主。
