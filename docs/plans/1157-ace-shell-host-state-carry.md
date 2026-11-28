---
plan_id: PLAN-1157
status: drafting
feature_name: ACE 宿主状态携带内建（shell.host/1 的 state_save 与类型化读取）
author: [ZCode]
created_at: 2026-11-28
updated_at: 2026-11-28
plan_revision: 1
current_step: 0
total_steps: 6
depends_on: [PLAN-1150]
supersedes_spec_components: [docs/specs/ace-migration/m2-host.md]
new_spec_components: []
touched_goals: [GOAL-003]
affects: [ace-migration/m2-host]
---

# [PLAN-1157] ACE 宿主状态携带内建（shell.host/1 的 state_save 与类型化读取）

## 0. 变更摘要

[Design 62](../design/62-ace-host-callback-lane.md) 阶段 2 的首个计划。给 `shell.host/1` 内建目录加一对状态携带内建：`state_save(key, value)` 把一个脚本值按动态值交给嵌入宿主的携带表，`state_load(key)` 把宿主保存的记录列表交回成动态值，另有四个按类型的读取（`state_load_int`、`state_load_text`、`state_load_bool`、`state_load_float`）把保存过的标量交回成静态类型。公开桥 `ShellHost` 加两个带默认实现的方法。不改 `HostCall` 的指令形状，不新增 MIR/ABC 指令。

交付后，auto-shell PLAN-084 的 T-03 让交互会话在 AV 上跨提交保留绑定：宿主在每次提交末尾生成保存尾巴，在下一次提交开头按类型还原。

**范围比 Design 62 第 2 版的阶段 2 小**：第 2 版设想的是「可携带文本的会话」，即扩展 PLAN-970 的公开会话 API。PLAN-1150 落地后，会话内的回调与 console 已经在 `run_shell_script` 上具备，执行中的取消在宿主回调前后被观察（§4 的探针），剩下的只有值无法跨运行携带。所以本计划只交付这一项，PLAN-970 的会话模型不动。

## 1. 目标

- 脚本能把任意类型的值交给宿主保存：标量按类型原样到达，其余（记录列表、列表、对象）转成 JSON 文本。
- 脚本能在后一次运行里取回：记录列表是可按下标和字段名访问的动态值；整数、文本、布尔、浮点取回后仍是静态类型，可以直接 `print` 与运算。
- 不实现这两个方法的宿主得到具名失败，不是静默的空值。
- 非目标：扩展 `auto_lang_core::ace_session`（PLAN-970 的冻结声明集模型）；动态值上的 `.len()`、`.to_str()` 与 `for … in`；类型化列表与名义记录按原类型取回；宿主侧携带表的生命周期与会话隔离（属嵌入宿主）；函数声明的携带（属嵌入宿主，经源码还原）；子进程的取消与回收（属宿主）。

## 2. 架构方案

沿 [PLAN-1150](archive/1150-ace-host-shell-callback-lane.md) 的机制：源级目录把六个名字映射到固定宿主符号，降级为宿主 import，执行器在 `PlatformCall` 分支分流。

`state_save` 的值形参记 `Dyn`，按 `json.stringify` 的既有规则在调用点放行任何实参类型并擦除（`lookup_callee_with_dynamic_args` 与 `coerce_dynamic`，PLAN-117/824）。执行器看擦除后的值：标量按类型交给宿主，其余经 `auto.json.stringify.v1` 转成 JSON 文本。读取时宿主交回 JSON 文本，`state_load` 经 `auto.json.parse.v1` 变成动态值，四个类型化读取在解析后的值上取标量并做类型核对。

## 3. 技术栈

- `experimental/ace/crates/core/src/source/shell_ops.rs`：目录与重载选择。
- `experimental/ace/crates/core/src/source/resolve.rs`：宿主内建调用点的动态实参擦除。
- `experimental/ace/crates/av-core/src/shell_host.rs`：规格表、准入与分派；`av/src/av.rs` 的 `PlatformCall` 分支。
- `experimental/ace/crates/lowering/src/hir_adapter.rs` 与 `av-core` 的声明面：符号与签名。
- `crates/auto-lang-ace-host/src/shell_bridge.rs`：公开桥。

## 4. 需求分析与背景调查

**授权**：用户 2026-11-28 在 auto-shell PLAN-084 上选定「补 auto-lang 接口，保持 PLAN-084 的验收不变」，并授权本会话在 auto-lang 另起计划、经独立评审与合入后回到 PLAN-084（PLAN-084 §4 的授权扩展）。本计划是 Design 62 阶段 2 的交付，沿同一授权。

**背景**（auto-shell PLAN-084 §8.10 的实测，候选 `av` 路径，auto-lang 主线 `26acc694c`）：

- `run_shell_script` 是无状态入口：每次运行从空程序开始，脚本里声明的变量与函数在运行结束后不存在。PLAN-084 的 V-03 要求同一会话的下一次提交能读到上一次的绑定。
- 宿主无法按名字取脚本的变量值，没有反射接口。值只能由脚本自己交出来，所以需要一对内建。
- 已有的机制：`json.stringify(value)` 的参数记 `Dyn`，在调用点对任何实参类型放行并擦除；`shell_query` 的返回就是经 `auto.json.parse.v1` 得到的动态值。脚本层的 `json.*` 名字在这条车道上默认不在作用域里（探针 01：`bind/source.undefined: no local named json in scope`），本计划的两个内建在执行器内部调用这两个符号，脚本只需要 `shell.host/1`。
- 已观察与待核实：解析器一侧的放行与擦除（`lookup_callee_with_dynamic_args`、`coerce_dynamic`）是读源码所见；`DynCast` 的降级臂目前由 `av.collections/1` 或 `json.value/1` 放行（`hir_adapter.rs` 的 `collections() || json_values()`），`shell.host/1` 车道能否走这条臂还没有实测，是 T-01 的第一个核实项。若走不通，退回按值的类型建五个保存重载（那时宿主生成的保存尾巴遇到放行范围之外的类型会编译失败，由嵌入宿主兜底）。
- 取回成动态值的标量不好用（探针 08～13，经 `shell_query` 交回 JSON 后观察）：`rows[0] + 1` 对数字元素可以（得 2）；`rows[0] + ""` 是运行期陷阱 `run/av.trap/DynTypeMismatch`；`rows[0].to_str()` 与 `rows.len()` 是 `bind/source.undefined`（`Dyn` 上没有这个方法）；`print(rows[0])` 是 `bind/source.console-argument`。所以标量必须按类型读取，不能只交回动态值。
- 字面量 `7.5` 是 `F32`（探针 14：`exit` 对 `(f32)` 没有重载），`5` 是 `I32`。
- 记录列表没有现成办法转成文本交给宿主：`export` 只有文本重载，f-string 对动态值是运行期陷阱，而且 `export` 会写进程环境变量。

**取消的观察点**（有界探针，仓外 `plan-artifacts/plan-084/probe-stage2`，只经两个公开 crate 嵌入，对 auto-lang 主线 `26acc694c`，dev 构建，2026-11-28 实测；一次运行 182 s）：

| 腿 | 脚本与设置 | 结局 | 用时 | 宿主回调次数 |
|---|---|---|---|---|
| A | 每次回调 2 ms 的循环（至多十万次），不取消 | `ResourceDenied(InstrSteps)` | 177 s | 71,428 |
| B | 同上，300 ms 时置位取消标志 | `Cancelled`，此前的输出保留在 console | 300 ms | 117 |
| C | 纯计算循环，不取消 | `ResourceDenied(InstrSteps)` | 1.5 s | 0 |
| D | 纯计算循环，50 ms 时置位 | `Cancelled` | 50 ms | 0 |
| E | 每次回调 2 ms 的循环，标志预先置位 | `Cancelled` | 12 ms | 0 |
| F | 每次回调 2000 ms 的循环，300 ms 时置位（回调在途） | `Cancelled` | 2007 ms | 1 |

读法：取消标志由调度器轮询，纯计算之间与回调返回之后都当拍可见（B、D）；回调在途时不被打破，要等回调自己返回（F）；燃料预算只数指令不数墙钟（A），时间上限只有 `wall`。

## 5. 详细设计

### 5.1 内建目录

能力位与类别仍是 `shell.host/1`，与 PLAN-1150 的六个内建相同。

| 脚本里的调用 | 符号 | 入 | 出 | 语义 |
|---|---|---|---|---|
| `state_save(key, value)` | `auto.shell.save.v1` | `Str`、`Dyn` | `Unit` | 值交给宿主；值形参放行任何类型 |
| `state_load(key)` | `auto.shell.load.v1` | `Str` | `Dyn` | 取回记录列表等容器 |
| `state_load_int(key)` | `auto.shell.load-int.v1` | `Str` | `I32` | 取回整数 |
| `state_load_text(key)` | `auto.shell.load-text.v1` | `Str` | `Str`（自有） | 取回文本 |
| `state_load_bool(key)` | `auto.shell.load-bool.v1` | `Str` | `Bool` | 取回布尔 |
| `state_load_float(key)` | `auto.shell.load-float.v1` | `Str` | `F32` | 取回浮点 |

- `state_save` 的值形参按 `json.stringify` 的规则选择：先按原实参类型找重载，找不到时 `Dyn` 形参放行任何类型（`lookup_callee_with_dynamic_args`）；命中的实参在调用点经 `coerce_dynamic` 擦除（`DynCast`）。键始终是文本。
- 名字归属与六个内建相同：裸名，仅在嵌入方请求 `shell.host/1` 时参与解析；脚本自己的同名函数优先。
- `Unit` 结果沿 `exit` 的惯例：import 签名记 `I32`。
- 读取只认 `I32`、`Str`、`Bool`、`F32` 四种静态类型：这条车道的字面量与变量就是这四种；`double`、`I64` 等类型的取回不建条目（§10）。

### 5.2 执行

- `state_save`：擦除后的值按运行期形状分流——整数、布尔、`F32`、`F64`、文本成为对应类型的宿主值（`F64` 展宽为 `f64`，`F32` 不丢精度）；其余（动态值、列表、对象、名义记录）经 `auto.json.stringify.v1` 取 JSON 文本成为记录值。交给宿主前，文本与 JSON 文本各受 1 MiB 上限约束；序列化超出 json 值预算或文本超限都是 `HostError::Resource`。然后调用宿主；宿主的拒绝或失败照 `shell.host/1` 的惯例成为 `ExecOutcome::Error`。
- 读取：取宿主交回的文本（同样 1 MiB），经 `auto.json.parse.v1` 变成值；节点或深度超限是 `Resource`；不是 JSON 是带符号的具名失败。`state_load` 直接交回解析得到的动态值；四个类型化读取在解析后的值上取对应标量，形状不符（文本不是数字、数字不是整数、是容器）是具名失败。
- 键不存在由宿主报告（宿主的 `load` 返回错误），成为具名失败；没有「空串当空列表」的特例。
- 取消与重入同车道：分派前查取消标志；回调在途时再次触达得 `host.reentry`。
- 什么都不打印。

### 5.3 执行中的取消（实测，随本计划写进规范）

两个内建沿 §4 的观察点，不新增取消机制：

- 分派前查标志：预置的标志在第一次回调之前就被看到（探针 E，12 ms，回调 0 次）。`state_save` 与五个读取都不会触达宿主。
- 两个内建的回调是即时的，没有子进程；在途回调的窗口（探针 F，2000 ms 的回调跑完才 `Cancelled`）在这里不出现。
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

默认实现返回 `ShellHostError::Failed("state carry is not supported by this host")`：不携带状态的宿主不用改，脚本用到这两个内建时得到具名失败。执行器的提供者 trait（av-core）有对应的一对方法与默认实现，桥的适配器原样转发；桥的 `StateValue` 是自己的公开类型，不露出 av-core 的类型。

### 5.5 执行契约

| 字段 | 内容 |
|---|---|
| 规则与边界 | AC-01～05。动态值上的限制同 PLAN-1150；标量必须经类型化读取才有静态类型 |
| 实际路径 | 裸名调用 → 目录（`state_save` 的值形参放行任何类型并擦除）→ 宿主 import → `PlatformCall` → 执行器分支 → `ShellHost::save`/`load` |
| 所有权与状态 | 交给宿主的是脱离 arena 的值；取回的值是 json 解析器产生的自有值，随帧释放 |
| 区分性用例 | 错误实现有三类：把标量也转成 JSON 文本交给宿主；类型化读取不核对形状；默认实现返回成功而不报错。见 §6 的 V-02、V-04、V-05 |

### 规范增量

| delta_id | 操作 | 目标 | 当前与交付规则 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-host.md` | 内建目录行加六个符号与放行规则；公开桥行加 `save`/`load`/`StateValue` 与默认失败；边界节写明执行中取消的观察点与标量取回的限制 | 让嵌入宿主能在多次运行之间携带值 | AC-01～05 |

## 6. 测试设计

以下均为拟执行，尚未运行。新用例每条在 10 秒内完成；日常测试不调 rustc。固定组：`cargo t ace-av`、`ace-facade`、`ace-source`。

| 用例 | AC / 不变量 | 输入或设置 | 入口 | 可观察的预期 | 覆盖边界 |
|---|---|---|---|---|---|
| V-01 | AC-01，名字归属 | 带 `shell.host/1` 的脚本调用六个内建；另备不带能力位、脚本自定义同名函数两个变体 | 普通 Auto 编译入口 | 带能力位的解析为六个 import 符号之一；不带的得普通未解析诊断；自定义的按用户函数走 | 六个符号各一遍 |
| V-02 | AC-02，按类型交回 | 脚本对不同的键依次保存整数、布尔、浮点、两种文本值、类型化列表、`shell_query` 的记录 | 车道执行，假宿主 | 宿主依次收到 `Int`、`Bool`、`Float`、`Text`、`Records`（列表的 JSON）、`Records`（记录的 JSON），值逐字节或数值相等 | 六种值形 |
| V-03 | AC-03，记录往返 | 脚本 `var rows = shell_query(..)` 后 `state_save("k", rows)`，下一次运行 `var rows = state_load("k")` | 车道执行与桥 | 宿主收到的 JSON 与 `shell_query` 交回的等价；取回后 `rows[0].name` 可读、`rows[0].n + 1` 得正确值 | 两条记录；嵌套成员 |
| V-04 | AC-03，类型化读取 | 宿主分别交回 `5`、`"你好"`、`true`、`1.5`；另交回 `"x"`、`1.5`、`[]`、空串、非 JSON 给类型化读取与 `state_load` | 车道执行 | 前四者取回后 `print` 与运算照常（整数加一、浮点加半）；形状不符与空串、非 JSON 是带符号的具名失败 | 四种类型各一；五种错形 |
| V-05 | AC-04，默认实现 | 只实现 PLAN-1150 四个方法的宿主 | 桥 | `state_save` 与五个读取各得 `shell.failed: state carry is not supported…`，运行结束 | 六个内建各一遍 |
| V-06 | AC-03，超限 | 宿主交回 1 MiB 加 1 字节；脚本保存一个超过 json 节点预算的列表 | 车道执行 | 都是 `Resource` | 文本与节点两种 |
| V-07 | AC-05，取消与重入 | 取消标志预置后调用 `state_save` 与 `state_load`；宿主在 `save` 里再触达内建 | 桥与 av-core 单元 | 前者 `Cancelled` 且宿主没被调用；后者 `host.reentry` | — |
| V-08 | AC-05，同跑 | 脚本 `print`、`state_save`、`state_load_text`、`print` 交错 | 桥 | console 按序，宿主的调用序列正确 | — |
| V-09 | AC-05，仓外消费者 | 仓外 consumer 只依赖两个公开 crate，模拟三次提交：第一次保存文本、整数与记录，第二次读取并再保存，第三次读取 | `plan-artifacts/plan-1157/` 下的 consumer | 第二、三次读到前一次的值；另备不实现 `save`/`load` 的反例 | Windows x64 |
| V-10 | AC-05，既有车道 | 不带新内建的既有用例 | `cargo t ace-av`、`ace-facade`、`ace-source` | 相对基面零变化 | 既有用例 |

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | 六个内建在带 `shell.host/1` 时解析为宿主 import；`state_save` 的值形参放行任何类型；不带能力位时不参与解析；脚本自定义的同名函数优先（V-01） |
| AC-02 | work | 整数、布尔、浮点、文本按类型到达宿主，列表与记录以 JSON 文本到达（V-02） |
| AC-03 | work | 记录保存成 JSON、取回后可按下标和字段名访问；标量经类型化读取取回后是静态类型；形状不符、非 JSON 与超限是具名结局（V-03、V-04、V-06） |
| AC-04 | work | 不实现 `save`/`load` 的宿主得到具名失败（V-05） |
| AC-05 | work | 签名不含 ACE 内部类型；取消与重入同车道；console 与两个内建可同跑；仓外消费者跨运行携带成功；既有固定组相对基面零变化（V-07～V-10） |
| AC-06 | review | 独立重放 V-01～V-10，核对 AC-01～05、SD-01 与实现一致；未改 `HostCall` 与 MIR/ABC |
| AC-07 | merge | 规范落盘并合入 master；工作树经 wt-guard 清理；auto-shell PLAN-084 收到可定位的交付提交与接口说明 |

## 8. 执行步骤

着手实施时，先在当前工具的 TODO 面板登记这些任务 ID。实施工作树 `D:/autostack/.wt/lang-1157/auto-lang`，分支 `plan-1157-dev`，基面为主检出的 master。证据放 `D:/autostack/plan-artifacts/plan-1157/`。

- [ ] T-01 核实机制并冻结设计
  - owner_stage: work。在工作树里用仓外探针与单元用例核实：`DynCast` 的擦除在这条车道上对整数、布尔、`F32`、两种文本值、类型化列表、动态值、名义记录各自可用（`json` 路径另有一处 `copy_age_record_element`，核对这条车道是否需要）；擦除后的值在执行器里能否按运行期形状区分标量；`shell_query` 交回的记录经序列化再解析是否等价。结果与改变设计的发现记在本节下。关联 AC-01～03。
- [ ] T-02 建立目录与分派
  - owner_stage: work。依赖 T-01。在 `shell_ops.rs` 加六个条目与值形参的放行规则，在 `resolve.rs` 的调用点加擦除，在 av-core 的规格表、准入与分派里加对应的类型与分支，提供者 trait 加 `save`/`load` 与默认失败。兑现 AC-01～04。
- [ ] T-03 公开桥与用例
  - owner_stage: work。依赖 T-02。桥加 `StateValue` 与两个带默认实现的方法，适配器转发；车道、单元与桥的用例落地。兑现 AC-05。
- [ ] T-04 跑固定组并准备消费者
  - owner_stage: work。依赖 T-03。跑 `cargo t ace-av`、`ace-facade`、`ace-source`，与基线对照；在证据目录建仓外 consumer 跑 V-09。起草 SD-01。兑现 V-10、V-09 与 AC-05 的最终证据。
- [ ] T-05 独立复审
  - owner_stage: review。基于冻结提交重放 V-01～V-10，核对 AC-01～05 与 SD-01，确认没有指令形状的改动。兑现 AC-06。
- [ ] T-06 合入与交接
  - owner_stage: merge。规范落盘，按 `AGENTS.md` §5 合入 master，wt-guard 后清树，向 auto-shell PLAN-084 交付提交号与接口说明。兑现 AC-07。

## 9. 复审记录

## 10. 待澄清事项

- 类型化读取只建 `I32`、`Str`、`Bool`、`F32` 四种：这条车道的字面量与变量就是这四种。保存 `double`、`I64`、`U32` 类型的值可以（放行任何类型），取回时没有对应的读取条目，出现需求时按同一机制加条目。
- 类型化列表与名义记录保存后以 JSON 文本到达宿主，取回只能是 `state_load` 的动态值：数字元素可做动态算术，但 `.len()`、`.to_str()`、`print` 不可用（§4 的探针）。恢复原类型需要宿主按源码还原，属嵌入宿主。
