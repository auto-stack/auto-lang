---
plan_id: PLAN-1157
status: drafting
feature_name: ACE 宿主状态携带内建（shell.host/1 的 state_save 与类型化读取）
author: [ZCode]
created_at: 2026-11-28
updated_at: 2026-11-29
plan_revision: 3
current_step: 0
total_steps: 6
depends_on: [PLAN-1150]
supersedes_spec_components: [docs/specs/ace-migration/m2-host.md, docs/specs/ace-migration/m2-os-apps.md]
new_spec_components: []
touched_goals: [GOAL-003]
affects: [ace-migration/m2-host]
---

# [PLAN-1157] ACE 宿主状态携带内建（shell.host/1 的 state_save 与类型化读取）

## 0. 变更摘要

[Design 62](../design/62-ace-host-callback-lane.md) 阶段 2 的首个计划。给 `shell.host/1` 内建目录加六个状态携带内建：`state_save(key, value)` 把一个脚本值交给嵌入宿主的携带表，`state_load(key)` 把宿主保存的容器交回成动态值，另有四个按类型的读取（`state_load_int`、`state_load_text`、`state_load_bool`、`state_load_float`）把保存过的标量交回成静态类型。公开桥 `ShellHost` 加两个带默认实现的方法。不改 `HostCall` 的指令形状，不新增 MIR/ABC 指令。

交付后，auto-shell PLAN-084 的 T-03 让交互会话在 AV 上跨提交保留绑定：宿主在每次提交末尾生成保存尾巴，在下一次提交开头按类型还原。

**范围比 Design 62 第 2 版的阶段 2 小**：第 2 版设想的是「可携带文本的会话」，即扩展 PLAN-970 的公开会话 API。PLAN-1150 落地后，会话内的回调与 console 已经在 `run_shell_script` 上具备，执行中的取消在宿主回调前后被观察（§4 的探针），剩下的只有值无法跨运行携带。所以本计划只交付这一项，PLAN-970 的会话模型不动。

## 1. 目标

- 脚本能把一个值交给宿主保存：标量按类型到达，其余（列表、对象、记录、动态值，含带浮点成员的）转成 JSON 文本。
- 脚本能在后一次运行里取回：容器是可按下标和字段名访问的动态值；整数、文本、布尔、浮点取回后仍是静态类型，可以直接 `print` 与运算。
- 不实现这两个方法的宿主得到具名失败，不是静默的空值。
- 非目标：扩展 `auto_lang_core::ace_session`（PLAN-970 的冻结声明集模型）；动态值上的 `.len()`、`.to_str()` 与 `for … in`；动态浮点的算术；类型化列表与名义记录按原类型取回；`I64`、`U32`、`char` 等类型的读取条目；宿主侧携带表的生命周期与会话隔离（属嵌入宿主）；函数声明的携带（属嵌入宿主，经源码还原）；子进程的取消与回收（属宿主）。

## 2. 架构方案

沿 [PLAN-1150](archive/1150-ace-host-shell-callback-lane.md) 的机制：源级目录把六个名字映射到固定宿主符号，降级为宿主 import，执行器在 `PlatformCall` 分支分流。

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
| 不能擦除的值 | 函数与闭包：校验期 `verify.dyn-cast`，没有跨度。第 1 版漏了这一条，第 2 版改为在解析处具名拒绝（§5.1） |
| `Unit` | 不是值：`state_save("u", f())` 其中 `f` 无返回值，得 `source.shell-host-argument`，没有 `(str, unit)` 的重载 |
| `char` | 运行期具名失败：`auto.shell.save.v1: value cannot be serialized: json.stringify: cannot serialize char`，宿主没被调用 |
| 保存侧的上限 | 没有「节点预算」这回事。七万元素的列表字面量在校验期就被拒（`Resource { TableEntries }`：函数表项 210,013 超过冻结预算 65,536）；循环 `push` 到第 65,537 个元素时得 `Resource { ListElems }`——两者都到不了保存。序列化只有深度上限；文本预算要在标量与 JSON 两条路径上各查一次（第 1 版漏了标量路径） |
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

- **可擦除的值域**：标量（`bool`、`int`、`float`、`char`、文本及其视图）、列表、对象、`nil`、名义记录、变体与动态值——也就是 `DynPack` 白名单接纳的类型。不能擦除的是函数与闭包：调用解析成功后，解析器对函数类型的值实参给出 `source.shell-host-argument`（`shell host builtin \`state_save\` takes a value, not a function …; a function is carried as source`），带调用的跨度，不留给校验器。`Unit` 从来不是值，没有对应的重载。
- 名字归属与六个内建相同：裸名，仅在嵌入方请求 `shell.host/1` 时参与解析；脚本自己的同名函数优先。
- `Unit` 结果沿 `exit` 的惯例：import 签名记 `I32`，作为表达式语句可以出现在任何位置。
- 读取只认 `I32`、`Str`、`Bool`、`F32` 四种静态类型：这条车道的字面量与变量就是这四种。

### 5.2 执行

- `state_save`：擦除后的值按运行期形状分流——整数、布尔、`F32`、`F64`、文本成为对应类型的宿主值（`F64` 保持精度，`F32` 展宽不丢）；其余（列表、对象、记录、动态值）经 `auto.json.stringify.v1` 取 JSON 文本成为记录值。保存侧的上限只有两种，都是 `HostError::Resource`：文本或 JSON 文本超过 1 MiB；序列化深度超过 json 原生的 256。保存没有节点预算。序列化不了的值（`char`）是带符号的具名失败，宿主没被调用。然后调用宿主；宿主的拒绝或失败照 `shell.host/1` 的惯例成为 `ExecOutcome::Error`。保存交给宿主的是副本，脚本自己的绑定在调用之后照常可用。
- 读取：取宿主交回的 JSON 文本（超过 1 MiB 是 `Resource`），经 `auto.json.parse.v1` 变成值；节点或深度超限是 `Resource`；不是 JSON——包括空串与纯空白——是带符号与键的具名失败 `<symbol>: state for \`<key>\` is not valid JSON: …`。`state_load` 直接交回解析得到的动态值；四个类型化读取在解析后的值上取对应标量，形状不符是具名失败 `<symbol>: state for \`<key>\` is not <an integer | text | a bool | a number>`。`state_load_float` 接受整数写法（`2` 读成 `2.0`）；`state_load_int` 对 `1.5` 与超出 32 位的整数拒绝。
- 键不存在由宿主报告（宿主的 `load` 返回错误），成为具名失败；没有「空串当空列表」的特例。
- 宿主的 `load` 交回的必须是 JSON：文本带引号，标量是它的 JSON 写法（`5`、`true`、`1.5`）。宿主怎么存是它自己的事。
- 资源结局的形态：`Resource` 一律报 `DynTypeNodes`（与 PLAN-1150 相同）；`ListElems` 与 `TableEntries` 是列表与函数表自己的上限，发生在保存之前。
- 取消与重入同车道：分派前查取消标志；回调在途时再次触达得 `host.reentry`。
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

默认实现返回 `ShellHostError::Failed(NO_STATE_CARRY)`，经桥成为运行结局 `Diagnostic { stage: "run", code: "av.error", message: "shell.failed: state carry is not supported by this host" }`；车道层直接挂宿主时消息没有 `shell.failed:` 前缀（前缀属于桥的错误类型，与 PLAN-1150 的拒绝相同）。不携带状态的宿主不用改。执行器的提供者 trait（av-core）有对应的一对方法与默认实现，桥的适配器原样转发；桥的 `StateValue` 是自己的公开类型，不露出 av-core 的类型。

**嵌入宿主用这对内建携带会话绑定时的四条约束**（auto-shell PLAN-084 的 T-03 据此实施，随 SD-01 写进规范）：

1. 函数声明经前导源码还原，不走携带表；函数或闭包类型的绑定不能保存，宿主生成的保存尾巴要把它排除在外。
2. 前导里的变量与用户新声明的同名 `fn` 冲突（`text/source.syntax`）：提交里出现 `fn X` 的声明时，宿主把绑定 `X` 从前导里去掉。
3. 同一作用域里重新声明变量是允许的，初始化式看得到先前的绑定（`var n = n + 1` 得 6）；其余绑定可以原样带回。
4. 裸表达式语句后面可以接保存尾巴；只有最后一条语句才可能是显示用的非 Unit 表达式，这一点与尾巴不冲突。

### 5.5 执行契约

| 字段 | 内容 |
|---|---|
| 规则与边界 | AC-01～05。动态值上的限制同 PLAN-1150；标量必须经类型化读取才有静态类型 |
| 实际路径 | 裸名调用 → 目录（`state_save` 的值形参放行任何值类型并擦除；函数值具名拒绝）→ 宿主 import → `PlatformCall` → 执行器分支 → `ShellHost::save`/`load` |
| 所有权与状态 | 交给宿主的是脱离 arena 的值的副本；取回的值是 json 解析器产生的自有值，随帧释放 |
| 区分性用例 | 错误实现有四类：把标量也转成 JSON 文本交给宿主；类型化读取不核对形状；默认实现返回成功而不报错；序列化器缺 `F32` 分支。见 §6 的 V-02、V-04、V-05、V-12 |

### 规范增量

| delta_id | 操作 | 目标 | 当前与交付规则 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-host.md` 的 PLAN-1150 节 | 另起「PLAN-1157」小节，接在同一张面表之后：内建目录行加六个符号与可擦除值域；记录形态行写明运行期形状的分流与 `load` 的 JSON 写法；错误行写明形状不符与非 JSON 的具名失败；上限行写明保存侧的两种上限、读取侧的文本预算，以及 `ListElems`、`TableEntries` 发生在保存之前；公开桥行加 `save`/`load`/`StateValue`、默认失败的结局形态与嵌入宿主的四条约束；永久验证行列出用例与固定组，并写明 `ace-host` 是共享同一批工具的宿主一致性组、不含这些用例；边界节把「会话里的文本状态……未交付」一条改成已交付的措辞，并写明执行中取消的观察点、动态浮点没有算术、函数值不可携带 | 让嵌入宿主能在多次运行之间携带值 | AC-01～05 |
| SD-02 | modify | `docs/specs/ace-migration/m2-os-apps.md` 的 984/SHELL 节 | 「会话内回调与执行中取消留待 Design 62 阶段 2」改为：值跨运行携带由 PLAN-1157 交付，链接到 m2-host 的小节；未验证项保持原样 | 这一句在 PLAN-1157 之后不再成立 | AC-01～05 |

## 6. 测试设计

以下为拟执行；T-02、T-03 落地后在本节下记实测。新用例每条在 10 秒内完成；日常测试不调 rustc。固定组：`cargo t ace-av`、`ace-facade`、`ace-source`、`ace-host`。

| 用例 | AC / 不变量 | 输入或设置 | 入口 | 可观察的预期 | 覆盖边界 |
|---|---|---|---|---|---|
| V-01 | AC-01，名字归属与值域 | 带 `shell.host/1` 的脚本调用六个内建；另备不带能力位、脚本自定义同名函数、键或元数不对、`Unit` 值、函数值五个变体 | 普通 Auto 编译入口 | 带能力位的解析为六个 import 符号之一；不带的得普通未解析诊断；自定义的按用户函数走且宿主零调用；键或元数不对得 `source.shell-host-argument`；函数值得带跨度的同码诊断，不是校验器的 `verify.dyn-cast` | 六个符号各一遍 |
| V-02 | AC-02，按类型交回 | 脚本对不同的键依次保存整数、布尔、浮点、自有文本、文本视图、整数值表达式（六次保存） | 车道执行，带携带表的假宿主 | 宿主依次收到 `Int(5)`、`Bool(true)`、`Float(7.5)`、`Text("你好")`、`Text("你")`、`Int(6)` | 六种值形 |
| V-12 | AC-02，容器与运行期形状 | 脚本保存类型化列表、`shell_query` 的记录、含浮点的列表、嵌套列表、对象字面量、`nil`，以及从记录里取出的标量成员与单条记录 | 车道执行 | 宿主收到 `Records("[1,2,3]")`、与 `shell_query` 交回的逐字相同的 JSON、`Records("[1.5,2.5]")`、`Records("[[1,2],[3]]")`、`Records("{\"a\":1}")`、`Records("null")`；成员是 `Int(3)` 与 `Text("a.txt")`，单条记录是它的 JSON | 含浮点的容器 |
| V-03 | AC-03，容器往返 | 第一次运行 `var rows = shell_query(..)` 后 `state_save("rows", rows)`；第二次 `var rows = state_load("rows")`，脚本 `print(rows[0].name + ":" + rows[1].name)` 与 `print((rows[0].n + rows[1].n).to_str())` | 车道执行与桥 | 第二次的 console 恰为 `a.txt:b.txt\n7\n` | 两条记录；嵌套成员 |
| V-04 | AC-03，类型化读取 | 宿主交回 `5`、`"你好"`、`true`、`1.5`、`6`；另交回 `1.5`、`"x"`、`[]` 给 `state_load_int`，`5` 给 `state_load_text`，`"x"` 给布尔与浮点读取；交回空串、纯空白、`not json`、`[1,]` 给 `state_load` | 车道执行 | 前四者取回后 `print` 与运算照常（console 恰为 `5\n你好\ntrue\n1.5\n6\n2\nyes\n`）；`6` 读成浮点得 `6`；形状不符是带符号与键的具名失败；非 JSON 是带符号的具名失败 | 四种类型；六种错形；四种非 JSON |
| V-05 | AC-04，默认实现 | 只实现 PLAN-1150 四个方法的宿主 | 车道执行与桥 | 六个内建各得 `state carry is not supported by this host`（桥上是 `run/av.error`，消息 `shell.failed: …`），回调一次都没发生 | 六个内建各一遍 |
| V-06 | AC-03，超限 | 宿主交回 1 MiB 加 1 字节；脚本保存十一轮翻倍后的文本（超过 1 MiB）；脚本保存装着两段 600 KiB 文本的列表；脚本循环 `push` 到七万元素；七万元素的列表字面量 | 车道执行与桥 | 前三者是 `Resource { DynTypeNodes }` 且宿主没被调用；第四个是 `Resource { ListElems }`，宿主没被调用；第五个在校验期得 `Resource { TableEntries }` | 读取、保存的标量路径、保存的 JSON 路径、两种到不了保存的上限 |
| V-07 | AC-05，取消与重入 | 取消标志预置后调用 `state_save` 与 `state_load_int`；宿主在 `save` 里再触达内建；宿主在 `save` 里起一次嵌套的 `run_shell_script` | 车道、av-core 单元、桥 | 前者 `Cancelled` 且宿主没被调用；后两者得 `host.reentry`，外层保存照常完成 | — |
| V-08 | AC-05，同跑 | 脚本 `print`、`state_save`、`print`、`state_load_text`、`print` 交错 | 车道与桥 | console 恰为 `a\nb\nlater\nc\n`，宿主的调用序列是 `save s`、`load s` | — |
| V-09 | AC-05，仓外消费者 | 仓外 consumer 只依赖两个公开 crate，模拟三次提交：第一次保存记录、文本、整数、浮点与两个列表，第二次读取并打印、再保存，第三次读取；另备不实现 `save`/`load` 的宿主、保存函数值的脚本、`char` | `plan-artifacts/plan-1157/` 下的 consumer 与桥用例 | 第二次的 console 恰为 `a.txt:b.txt\n7\n3\n你好\n5\n1.5\n`，第三次得 `6`；反例各得具名诊断 | Windows x64 |
| V-10 | AC-05，既有车道 | 不带新内建的既有用例 | `cargo t ace-av`、`ace-facade`、`ace-source`、`ace-host` | 相对基面逐用例零变化；PLAN-1150 的 19 条车道用例与 14 条桥用例照常通过。`ace-host` 是 `ace-conformance` 自己的套件，与本计划共享同一批工具，作为回归对照一并运行 | 既有用例 |
| V-11 | AC-03，资源终态 | 一次既有保存又有读取的运行 | 车道执行 | arena 账本闭合：分配与释放逐个对应，存活为零 | — |

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | 六个内建在带 `shell.host/1` 时解析为宿主 import；`state_save` 的值形参放行可擦除值域里的任何类型，函数值在调用处具名拒绝；不带能力位时不参与解析；脚本自定义的同名函数优先（V-01） |
| AC-02 | work | 整数、布尔、浮点、文本按类型到达宿主，列表、对象、记录与动态值以 JSON 文本到达，含浮点成员的容器也能序列化；分流按运行期形状（V-02、V-12） |
| AC-03 | work | 容器保存成 JSON、取回后可按下标和字段名访问；标量经类型化读取取回后是静态类型；形状不符、非 JSON 与超限是具名结局；保存后原绑定仍可用；账本闭合（V-03、V-04、V-06、V-11） |
| AC-04 | work | 不实现 `save`/`load` 的宿主得到具名失败（V-05） |
| AC-05 | work | 签名不含 ACE 内部类型；取消与重入同车道；console 与两个内建可同跑；仓外消费者跨运行携带成功；既有固定组相对基面零变化（V-07～V-10） |
| AC-06 | review | 独立重放 V-01～V-12，核对 AC-01～05、SD-01、SD-02 与实现一致；未改 `HostCall` 与 MIR/ABC |
| AC-07 | merge | 规范落盘并合入 master；工作树经 wt-guard 清理；auto-shell PLAN-084 收到可定位的交付提交、接口说明与嵌入宿主的四条约束 |

## 8. 执行步骤

着手实施时，先在当前工具的 TODO 面板登记这些任务 ID。实施工作树 `D:/autostack/.wt/lang-1157/auto-lang`，分支 `plan-1157-dev`，基面为主检出的 master。证据放 `D:/autostack/plan-artifacts/plan-1157/`。

- [x] T-01 核实机制并冻结设计
  - owner_stage: work。用仓外探针核实：调用点擦除在这条车道上对哪些值形可用、需不需要放开降级或校验的门；擦除后的值在执行器里能否按运行期形状区分；保存侧有哪些上限、各在何处发生；宿主追加的尾巴与前导会不会与用户的提交冲突。结果与改变设计的发现记在本节下。关联 AC-01～03。
  - 2026-11-29 完成。仓外探针 `plan-artifacts/plan-1157/probe`（只依赖 `auto-lang-core` 与 `auto-lang-ace-host` 两个 path 依赖，指向本工作树；冷构建 99s）。四轮运行：L 腿（`t01-run-1.log`）量擦除与读取，M 腿（`t01-run-2.log`）量上限与余下的值形，N 腿（`t01-run-3.log`）量动态浮点算术，T 腿（`t01-run-4.log`）量宿主尾巴与前导。结果就是 §4「T-01 机制核实」那张表。改变设计的发现三条：函数值不能擦除（改为解析处具名拒绝）、序列化器缺 `F32` 分支（补上）、保存侧没有节点预算（§5.2 与 V-06 改写）。没有需要放开的门，设计冻结在第 2 版。
- [x] T-02 建立目录与分派
  - owner_stage: work。依赖 T-01。在 `shell_ops.rs` 加六个条目与值形参的放行规则；在 `resolve.rs` 的调用点加擦除与函数值的具名拒绝；在 av-core 的规格表、准入与分派里加对应的类型与分支，提供者 trait 加 `save`/`load`、`StateValue` 与默认失败；在 `json_value.rs` 的序列化里补 `F32` 分支。单元与车道用例落地（V-01～V-06、V-11、V-12 与重入）。兑现 AC-01～04。
  - 2026-11-29 完成。改动：`shell_ops.rs` 六个条目与 `Dyn` 形参的放行规则（`Unit` 除外）；`resolve.rs` 调用点对 `Dyn` 形参擦除、函数值具名拒绝；`av-core/src/shell_host.rs` 规格表加 `Param::Dyn` 与 `Ret::Bool`、`Ret::F32`，`StateValue`、`ShellHostProvider::save`/`load` 与默认失败（`NO_STATE_CARRY`），分派里保存按运行期形状分流、两条路径各查 1 MiB，读取经 json 解析器、类型化读取核对形状；`json_value.rs` 序列化加 `F32` 分支（只加这一个分支，文件其余部分不重排）。`av.rs` 没有改：`PlatformCall` 分支按符号分派，新符号落在既有的 `ShellOutcome::Value` 臂上。
  - 用例：目录单元 5 例（`t02-core-2.log`；2 例是新的，1 例由六个符号改成十二个）；av-core 单元 14 例（`t02-avcore-5.log`；新增 5 例：标量与文本预算、默认拒绝、类型化读取与错形、非 JSON 与缺键、`save` 里的重入）；json 序列化单元 1 例（`t02-json-2.log`）；车道 `plan1157_state_carry.rs` 22 例（`t02-lane-11.log`，合计 5.03s），覆盖 V-01～V-06、V-11、V-12 与重入。本计划自己的文件里零编译器警告。
  - 被实测纠正过的用例预期：文本切片 `s[0..2]` 按标量计（得两个字符）；七万元素的列表字面量到不了运行（`TableEntries`），循环 `push` 到第 65,537 个元素得 `ListElems`；资源结局的类别是枚举，`Resource` 一律报 `DynTypeNodes`；`[s, s]` 得 `source.move-required`；动态浮点没有算术（与状态携带无关）。
- [x] T-03 公开桥与用例
  - owner_stage: work。依赖 T-02。桥加 `StateValue` 与两个带默认实现的方法，适配器转发；桥用例落地（V-03～V-09 经 `run_shell_script`）。兑现 AC-05 的桥侧证据。
  - 2026-11-29 完成。`shell_bridge.rs` 加公开的 `StateValue`（带 `From<av-core 的 StateValue>`）、`NO_STATE_CARRY`、`ShellHost::save`/`load` 的默认实现（`ShellHostError::Failed`，经桥成为 `shell.failed: …`）与适配器转发；签名不含 ACE 内部类型。用例 `tests/p1157_state_carry_bridge.rs` 8 例（`t03-bridge-4.log`，合计 0.08s，`#![cfg(windows)]`）：三次提交的往返（V-03、V-04：第二次的 console 恰为 `a.txt:b.txt\n7\n3\n你好\n5\n1.5\n`，第三次得 `6`，宿主的调用序列逐项相同）、默认宿主对六个内建的拒绝（V-05：`run/av.error`，消息 `shell.failed: state carry is not supported by this host`）、预置取消标志（V-07）、同跑（V-08）、超限（V-06：`DynTypeNodes`）、函数值的源码诊断、`save` 里起嵌套运行的 `host.reentry`、缺键。PLAN-1150 的 14 例桥用例照常通过（`t03-bridge-p1150.log`）。V-09 的仓外消费者留在 T-04。
- [x] T-04 跑固定组并准备消费者
  - owner_stage: work。依赖 T-03。跑 `cargo t ace-av`、`ace-facade`、`ace-source`、`ace-host`，与基线对照；在证据目录建仓外 consumer 跑 V-09 的三次提交与三个反例。起草 SD-01 与 SD-02。兑现 V-09、V-10。
  - 2026-11-29 完成。四个固定组在分支尖端 `f550b7255` 与基面 `24ab823a1`（与主线的合并基）各跑一轮，逐用例对照（`t04-groups.log`、`groups-{head,base}-{av,rest}/run/results.json`，对照输出 `t04-compare.txt`）。**本分支红而基面绿的用例为 0**。两边都红的 29 条是基线既有红：`ace-av` 的 `c_provider_1125` 8 条与 `py_lane_probe_1094` 7 条、`ace-facade` 的 `p969_t02_console_lane_grants_and_capture`、`ace-host` 的 `governance` 7 条与 `rust_lowering` 2 条等共 11 条、`ace-source` 的 `packages` 2 条。基面红而本分支绿的 3 条（`bstr_1064_t01_longest_chain_probe`、`sys973_v03_process_spawn_capture_timeout_exit`、`mir_native_rounds_failure_liveness_and_caps`）都在与本计划无关的模块里，对负载敏感。只在本分支上的 39 条全是本计划的新用例，全绿；只在基面上的 1 条是改名的 `catalog_lists_six_fixed_symbols`。PLAN-1150 的 19 条车道用例与 14 条桥用例照常通过。
  - 计数：`ace-av` 1930 条，1915 过、15 红（基面 1902 条，17 红）；`ace-facade` 122 条，121 过、1 红（基面 114/1）；`ace-source` 1172 条，1170 过、2 红（基面 1170/2）；`ace-host` 145 条，134 过、11 红（基面 133/12）。准备：本分支 `ace-av` 498s、其余三组 39s；基面 `ace-av` 656s、其余 68s（与别的会话并发，`-j 4`）。运行：73s、146s、113s、150s。新用例最长 7.69s（`a_list_past_the_element_limit_never_reaches_the_save`：七万次 `push` 加七万元素的字面量），其余都在 0.3s 以内。
  - 跑法上的两个事实，留给后来的人：其一，`ace-av` 要单独准备与运行——四组一起准备时，后面的组重编了 `av-worker.exe`，第一组的工具回执就对不上，驱动以 `PREPARATION_REQUIRED` 拒绝整次运行；其二，同一工作树上不能同时跑两份固定组脚本，它们会互相还原工作树、互相删证据（这次踩过，废了两轮）。
  - V-09 的仓外消费者：`plan-artifacts/plan-1157/probe`（`Cargo.toml` 只依赖 `auto-lang-core` 与 `auto-lang-ace-host` 两个 path 依赖，指向本工作树）。最终状态下的运行 `t04-probe-run.log`（冷构建 172s，54 腿）：同一宿主上先保存后读取、跨多次 `run_shell_script` 调用（L1 保存整数、布尔、浮点、两种文本、列表与记录；L2 取回得 `5 true 7.5 你好 6 8`、`a.txt:b.txt 7`、`3`），三个反例各得具名诊断（不实现 `save`/`load` 的宿主：`shell.failed: state carry is not supported by this host`；`char`：`cannot serialize char`；函数值：`bind/source.shell-host-argument`）。桥用例 `v03_v04_state_crosses_three_runs_through_the_public_entry` 是同一件事在仓内的三次提交。探针的构建产物已删除以腾出磁盘，探针源码与四轮日志保留。
  - SD-01 与 SD-02 已落到 `m2-host.md`（另起 PLAN-1157 小节，改 PLAN-1150 边界的最后一条）与 `m2-os-apps.md`（984/SHELL 一段）。
- [ ] T-05 独立复审
  - owner_stage: review。基于冻结提交重放 V-01～V-12，核对 AC-01～05 与 SD-01、SD-02，确认没有指令形状的改动。兑现 AC-06。
- [ ] T-06 合入与交接
  - owner_stage: merge。规范落盘，按 `AGENTS.md` §5 合入 master，wt-guard 后清树，向 auto-shell PLAN-084 交付提交号、接口说明与嵌入宿主的四条约束。兑现 AC-07。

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

## 10. 待澄清事项

- 类型化读取只建 `I32`、`Str`、`Bool`、`F32` 四种：这条车道的字面量与变量就是这四种。保存其他数值类型可以（放行任何值类型），取回时没有对应的读取条目，出现需求时按同一机制加条目。
- `char` 能擦除但序列化器不接受，保存它是运行期的具名失败。它是 json 值域之外的类型，本计划不为它加条目。
- 类型化列表与名义记录保存后以 JSON 文本到达宿主，取回只能是 `state_load` 的动态值：整数元素可做动态算术，浮点元素不能，`.len()`、`.to_str()`、`print` 都不可用。恢复原类型需要宿主按源码还原，属嵌入宿主。
- 动态浮点没有算术（`DynTypeMismatch`），`shell_query` 交回的浮点字段也一样。这是动态值车道既有的性质，本计划不扩展，建议路由给动态值车道的属主。
