---
plan_id: PLAN-1150
status: archived
feature_name: ACE 宿主 Shell 回调车道（shell.host/1 内建目录与公开桥 run_shell_script）
author: [ZCode]
created_at: 2026-11-28
updated_at: 2026-11-28
plan_revision: 3
current_step: 7
total_steps: 7
depends_on: [PLAN-964, PLAN-117, PLAN-120, PLAN-1124, auto-shell/PLAN-084]
supersedes_spec_components: [docs/specs/ace-migration/m2-host.md, docs/specs/ace-migration/m2-os-apps.md]
new_spec_components: []
touched_goals: [GOAL-003]
affects: [ace-migration/m2-host, ace-migration/m2-os-apps]
---

# [PLAN-1150] ACE 宿主 Shell 回调车道（shell.host/1 内建目录与公开桥 run_shell_script）

## 0. 变更摘要

[Design 62](../../design/62-ace-host-callback-lane.md) 的首个计划。让嵌入宿主经公开接口向 AV 脚本提供 Shell 回调：新增**返回真实值的宿主内建目录** `shell.host/1`，仿照既有的 `widget.host/1`；`auto-lang-ace-host` 新增入口 `run_shell_script`，签名里不出现 ACE 内部类型。不改 `HostCall` 的指令形状，不新增 MIR/ABC 指令。

交付后，auto-shell PLAN-084 可以在 AV 上按原有写法运行 `system(cmd) -> Str`、`shell_query(cmd) -> 记录列表`、`shell_run(cmd) -> int`、`system_status() -> int`、`export(k, v)`、`exit(code)`，并用 `rows[0].name` 访问记录。宿主拒绝成为一次带诊断文本的运行错误。

**第 2 版修订**（T-01 实测后）：第 1 版设计的是平台操作族加纯 Auto 包装，并预留了「脚本车道动态记录」作为后续阶段。T-01 推翻了这两点的前提，机制改为宿主内建目录，动态记录随 `shell_query` 一并交付。目标与对 auto-shell PLAN-084 的承接不变；详见 §4 的 T-01 记录与 §9。

**第 3 版修订**（两轮独立终审之后）：第 2 版的 §5.3 把记录说成由 arena 拥有，§5.4 给 `ShellHost` 标了并未交付的 `Send`，首次终审指出与实测不符；`shell_run` 的输出按 §5.4 本该进 console 捕获，实现却丢弃了。第 3 版按实测改写这几处，加上终审要求的三条（拒绝在任何宿主回调之前、挂载不暴露可乱序释放的作用域对象、前端在 VM 栈的线程上编译），并给 `ShellHost` 加 `query`、`query_from_run` 与 `last_status`——同一条命令 `system` 要纯文本、`shell_query` 要记录，一个入口无法兼顾；退出码因此改由宿主报告。目标、验收的 ID 与对 auto-shell PLAN-084 的承接不变，沿第 4 节记录的授权继续。

## 1. 目标

- 回调带文本进，带文本或记录出，并与 `print` 在同一次执行里可用。
- 记录以动态值交付，脚本可以按下标和字段名访问，写法与 AutoVM 上一致。
- 宿主拒绝或失败不被吞掉：求值以运行错误终止，消息带宿主给的文本。
- 回调返回后执行器观察取消标志，后续宿主调用不再派发。
- 公开入口的签名里没有 ACE 内部类型，auto-shell 只依赖 `auto-lang-core` 与 `auto-lang-ace-host` 两个公开 crate。

非目标：

- 改 `HostCall` 的指令形状，或任何 MIR/ABC ISA 变更。若实施中发现非改不可，停止并回到用户做 ISA 评审。
- 会话里的文本状态与执行中取消（Design 62 的阶段 2）。
- 完整旧脚本方言的兼容，以及指令步数预算的请求面调整。

## 2. 架构方案

沿 [Design 62](../../design/62-ace-host-callback-lane.md) §2 的取舍。链路为：

```
脚本 system(cmd) → 前端内建目录 shell.host/1（resolve 拦截裸名）
  → 降级为宿主 import（PlatformCall 指令，既有形状）
  → 执行器 PlatformCall 分支：在查平台操作表之前分流
  → 宿主对象 ShellHost → 真实 Value（Str / Dyn 记录列表 / I32）写回槽位
```

这条路复用三样已交付的东西：`widget.host/1` 的目录与分派方式、`json.value/1` 的动态值返回、普通 Auto 车道的脚本方言。

## 3. 技术栈

- `experimental/ace/crates/core/src/source/`：新增内建目录（仿 `widget_host_ops.rs`），以及普通 Auto 解析路径上对裸名的拦截。
- `experimental/ace/crates/lowering/src/hir_adapter.rs`：由目录生成宿主 import 声明。
- `experimental/ace/crates/av-core/src/`：新增准入与分派模块（仿 `widget_host.rs`、`json_value.rs`），`host.rs` 的结构准入，`av.rs` 的 `PlatformCall` 分支，以及把宿主对象带进执行状态。
- `experimental/ace/crates/av/src/`：带宿主对象的运行入口。
- `crates/auto-lang-ace-host/src/shell_bridge.rs`：公开 trait 与入口。
- 验证入口：`cargo t ace-av`、`cargo t ace-host`、`cargo t ace-facade`；前端有改动时补 `cargo t ace-source`（`scripts/test-groups.toml` 的固定组）。

## 4. 需求分析与背景调查

**授权**（2026-11-28）：用户在 auto-shell PLAN-084 的结构化提问中答复——解除方向选「补 auto-lang 接口，保持 PLAN-084 验收」，并授权本会话在 auto-lang 另起计划（经 auto-plan-new 与 ISA 评审），在独立工作树实施并落主线，再回到 PLAN-084。未设预算或自动续行上限。允许的范围是本仓为 PLAN-084 交付宿主回调车道；改写 PLAN-084 的验收不在其内。

**事实来源**：auto-shell PLAN-084 §8.3、§8.4。

### T-01 记录（2026-11-28，工作树 `plan-1150-dev` @ `65e3fbd90`）

探针是仓外的临时 consumer，放在 `D:/autostack/plan-artifacts/plan-1150/probe`，path 依赖指向本计划的工作树；工作树本身零改动。三条车道各一组：

| 车道 | 配方来源 | 记录 |
|---|---|---|
| sys 装配 | `sys_d01_d06_1064.rs` 的 `compile_sys` | `t01-lane-probe-2.log`，sha256 `cbeef085…5fbf` |
| 普通 Auto | `plan1124_json_csv.rs` 的 `lower`，`execute_sched` 带 console | `t01-auto-lane.log`、`t01-auto-lane-2.log`，sha256 `2011399b…1e5c`、`1a0dfee7…cf20` |
| AGE 包 | `plan116_dynamic_equality.rs` 的 `prepare` | `t01-age-dyn.log`，sha256 `18c5bfd6…eaed` |

**第 1 版的六条假设，逐条核实**：

| 假设 | 结果 | 实测 |
|---|---|---|
| H1 前端无需并行符号表 | **不成立** | 前端有一张并行的平台操作表 `PLATFORM_SOURCE_OPS`（`core/src/source/platform_io.rs`）。新增平台操作要在前端表和执行器表各登记一次 |
| H2 结果槽位挂在账本上 | 读源码成立，但不再需要 | 账本是 `PlatformResourceLedger`，条目带 `LedgerPayload`。内建目录方案不产生槽位 |
| H3 包装能用 `fail(...)` 终止 | **不成立** | sys 车道得 `unknown function 'fail'`、`unknown function 'panic'`（S1a、S1b）。`fail` 只在 `auto_language` 下被识别（`binding.rs:3795`） |
| H4 console 与平台操作同模块可过准入 | 成立，但代价大 | 授权齐了能过。可是 sys 包装带出传递的能力位要求：缺 `platform.io.write` 或 `platform.mem` 时整次运行被拒（S1c、S2、S7） |
| H5 适配后端转交非 shell 操作 | 成立 | 同上，由 Win32 后端服务 |
| H6 `AceRequest` 无需改动 | 成立 | — |

**改变设计的三个发现**：

1. **执行器已有返回真实值的宿主原语族。** `av.rs` 的 `PlatformCall` 分支在查平台操作表之前，先分派 `json.value/1` 与 `widget.host/1` 两族：参数取 `Value`，结果把 `Str`、`Object`、`List` 或标量直接写回槽位；宿主错误经 `HostError::Io(message)` 变成带消息的 `ExecOutcome::Error`。`widget.host/1` 的 `code_editor_text(str) -> StrOwned` 与 `system(cmd) -> Str` 是同一形状。源级目录在 `core/src/source/widget_host_ops.rs`。
2. **动态值支持试点脚本的访问写法。** AGE 包车道里，`json.parse` 得到的值可以 `rows[0].name + ":" + rows[1].name`，得 `a.txt:b.txt`（G1）；成员读 `row.label`、下标 `xs[0]`、数值成员 `row.n + 1` 均可用（G2、G3、G7）。不可用的是 Dyn 上的 `.len()` 与 `for … in`（G4、G5）；缺成员读是运行期陷阱 `ObjectMissing`（G8）。
3. **普通 Auto 车道更接近 ash 的方言。** 顶层语句无需 `fn main`（A2）、无类型参数且隐式返回的函数与无类型 `fn main()`（A7）、闭包值（A10）、f-string 插值（A12）都可用。仍不可用：列表字面量（A8）、`.split()`、`.lines()`、`.to_uint()`（A9，提示用 `.parse_u64()`）、记录字段视图参与拼接（A16）；`try/catch` 能编译但接不住 `DivByZero` 陷阱（A11）。`json.parse` 宿主原语在这条车道的纯源码入口不可达（B1～B11），带类型的记录字段连 `.clone()` 之后也不能当文本用（S4a、S4b）。

**由第 3 点留下的一个未决项**：动态值的成员读与下标当时只在 AGE 包车道实测过。T-03 已在普通 Auto 的纯源码入口实测：支持（§8 的 T-03）。

### 角色与工作树

实施：本会话（ZCode），`D:/autostack/.wt/lang-1150/auto-lang`，分支 `plan-1150-dev`（2026-11-28 已建，基面 master@`65e3fbd90`）。独立复审：另一上下文，同一工作树。收尾：合入者按 `AGENTS.md` §5。证据目录 `D:/autostack/plan-artifacts/plan-1150/`。

## 5. 详细设计

### 5.1 内建目录

能力位 `shell.host/1`，类别同名。宿主 import 的符号形如 `auto.shell.<verb>.v1`，全部经 `PlatformCall` 调用。

| 脚本里的调用 | 符号 | 入 | 出 | 语义 |
|---|---|---|---|---|
| `system(cmd)` | `auto.shell.system.v1` | `Str` | `StrOwned` | 宿主执行并捕获，返回 stdout，去掉末尾的全部 CR/LF |
| `shell_query(cmd)` | `auto.shell.query.v1` | `Str` | `Dyn` | 宿主交回记录的 JSON（通常是对象数组）；空或纯空白的应答是空列表 |
| `shell_run(cmd)` | `auto.shell.run.v1` | `Str` | `I32` | 宿主执行并捕获；捕获的两条流作为本次运行的 console 输出写出，返回退出码 |
| `system_status()` | `auto.shell.status.v1` | 无 | `I32` | 最近一次宿主执行的退出码，由宿主经 `last_status` 报告——`run` 与 `query` 两条路径执行的命令都算 |
| `export(key, value)` | `auto.shell.export.v1` | `Str`、`Str` | `I32` | 导出环境变量，0 为成功 |
| `exit(code)` | `auto.shell.exit.v1` | `I32` | `Unit` | 终止求值，`ExecOutcome::Exit { code }` |

**名字的归属**：这些是裸名，脚本可能自己定义同名函数。规则是用户定义优先——作用域里有同名局部或函数时按普通解析走；能力位未请求时，目录完全不参与解析。

**记录的形态**：宿主以 JSON 文本交回记录，内建用既有的 JSON 解析器（`json.value/1`）把它变成 `Dyn`。`[{"name":"a.txt"},{"name":"b.txt"}]` 这样一条 `ls` 管道的结果，脚本就可以 `rows[0].name`。

### 5.2 执行、错误与取消

- 同步执行，全部在调用方线程。宿主 import 的结构准入在 `verify_mir` 里的 `shell_host::validate_import`，类别、能力位、预算与签名逐项核对。能力位是解析期的门；单模块的 `execute_sched` 车道没有运行期的能力位授权检查。console 的授权由公开桥在运行前核对（见 5.4）。
- 宿主拒绝或失败：宿主返回错误，执行器得 `HostError::Io(message)`，求值以 `ExecOutcome::Error { message, span }` 终止。该次运行里宿主不再被调用。消息带宿主给的文本，例如 Shell 的安全策略拒绝。
- 命令非零退出不是错误：`system()` 照常返回输出，退出码经 `system_status()` 可读。这与 AutoVM 上 `system()` 的既有语义一致。
- 取消：分派前先查取消标志，标志置位则得 `ExecOutcome::Cancelled`，宿主不被调用。宿主自己持有请求里的同一个标志，在回调内部自行检查；回调返回后的下一条内建调用因这一查而被拦下。
- 重入：宿主回调里再进入执行器，得既有的 `host.reentry` 具名拒绝。
- `shell_run` 捕获的两条流经执行器写进 console：同一个 console 宿主、同一套字节预算，先 stdout 后 stderr，不修整。所以带 `shell_run` 的模块与打印模块一样需要 console 宿主。

### 5.3 资源上限

- 每次调用每条流 1 MiB，沿 `json.value/1` 的文本预算；记录的 JSON 文本同样 1 MiB，节点数与解析深度上限也沿用它。文本、JSON 文本、节点或深度任一超限都是 `ExecOutcome::Resource`，不把截断当成功，也不改写成文本错误。`shell_run` 写进 console 的字节另计入 console 的输出预算。
- 宿主交回的记录与文本都是脱离 arena 账本的 Rust 自有值（句柄没有 arena hook），随帧释放，由 Rust 所有权回收；arena 账本本身闭合。运行期间它们受执行器既有的活槽位预算约束，超出得 `Resource { SlotBytes }`。脱离账本的文本不计入活槽位字节，只按每次调用受限。本计划不新建任何宿主侧槽位或账本。

### 5.4 公开桥

```rust
pub struct ShellRun { pub status: i32, pub stdout: Vec<u8>, pub stderr: Vec<u8> }
pub enum ShellHostError { Denied(String), Failed(String) }
pub trait ShellHost {
    fn run(&mut self, cmd: &str) -> Result<ShellRun, ShellHostError>;
    fn last_status(&mut self) -> i32;
    fn query(&mut self, cmd: &str) -> Result<String, ShellHostError>;        // 默认：query_from_run
    fn query_from_run(&mut self, cmd: &str) -> Result<String, ShellHostError>; // 默认：取 run 的 stdout
    fn export(&mut self, key: &str, value: &str) -> Result<(), ShellHostError>;
}
pub fn run_shell_script(request: &AceRequest, host: &mut dyn ShellHost) -> AceRunReport;
```

内建各取所需：`system` 用 `run` 的 stdout，`shell_run` 用 `run` 的两条流与退出码（流由执行器写进 console 捕获，宿主自己不打印），`shell_query` 用 `query` 交回的 JSON，`system_status` 用宿主自己的 `last_status`。Shell 有结构化查询路径的宿主覆写 `query`；只对一部分命令走结构化路径的，其余以 `query_from_run` 回退——那是默认实现的具名入口，从覆写里调用 `query` 本身只会回到覆写。退出码由宿主报告而不是由桥从 `run` 的结果里记：`query` 的路径同样可能执行命令。`ShellHost` 不带 `Send` 约束：执行在调用方线程上，宿主只在那一线程被调用。

`request` 沿用既有字段，`AceRequest` 不改。`console` 是 console 的唯一授权来源；`cancel` 是宿主的标志；`wall` 限界。argv、stdin 文本、非默认入口、额外能力位、`grants` 与 `provider` 都不是本车道的东西，各得具名拒绝。脚本写 console（`print`、`eprint` 或 `shell_run`）而请求未选 console，同样在运行前拒绝，宿主零调用。

前端（编译、实例化、降级、校验）在标准 VM 栈的线程上进行（`vm_thread_stack_size`，缺省 16 MiB）：前端对嵌套成员链递归，1 MiB 的主线程装不下。执行留在调用方线程。

### 5.5 执行契约

| 字段 | 内容 |
|---|---|
| 规则与边界 | AC-01～05。支持范围是普通 Auto 车道的脚本。排除项见 §1 的非目标；Dyn 上的 `.len()` 与 `for … in` 不在本计划内 |
| 实际路径 | 裸名调用 → `shell.host/1` 目录（resolve 拦截）→ 宿主 import → `PlatformCall` → 执行器分支（重入守卫、取消；`shell_run` 的流写 console）→ `ShellHost` → `Value` 入槽 |
| 所有权与状态 | 宿主交回的值是脱离 arena 账本的 Rust 自有值，随帧释放，受活槽位预算约束。成功：调用、入槽、随帧释放。拒绝：`Error` 终止，其后无宿主调用。取消：`Cancelled`，宿主未被调用。运行结束：arena 分配与释放相抵，宿主值占用的内存回落 |
| 区分性用例 | 合法对照是文本与记录原样往返。错误实现有三类：把拒绝吞成空串；回调后仍派发下一条内建；用户同名定义被内建抢占。见 §6 的 V-04、V-07、V-09 |
| 判据与收口 | 判据是假宿主记录的调用序列、console 捕获的字节、`ExecOutcome` 与 arena 的存活计数。work 阶段填收口证据；review 阶段独立重放 |

### 规范增量

| delta_id | 操作 | 目标 | 当前与交付规则 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-host.md` | 已验接口表新增 `shell.host/1` 目录、`ShellHost` 与 `run_shell_script`；边界节写明各项上限与结局、宿主值的归属与释放、闭包式挂载、`shell_run` 输出的去向、运行前的各项拒绝、Dyn 上的限制、不改 `HostCall` | 给嵌入宿主（首先是 auto-shell）一个带文本与记录返回的回调面 | AC-01～05 |
| SD-02 | modify | `docs/specs/ace-migration/m2-os-apps.md` | 984/SHELL 行补本计划的交付与证据指针 | 上游交接可定位 | AC-07 |

## 6. 测试设计

V-01～V-20 已执行；V-21、V-22 随第二轮返修落地，均已执行。逐条落点、结果与耗时见 §8 的 T-05 第二轮与第三轮记录。新用例每条须在 10 秒内完成，含准备与清理；日常测试不调 rustc。固定组：`cargo t ace-av`、`cargo t ace-host`、`cargo t ace-facade`，前端有改动时补 `cargo t ace-source`；本次降级器也有改动，另加 `ace-lowering`。

| 用例 | AC / 不变量 | 输入或设置 | 入口 | 可观察的预期 | 断言与证据 | 覆盖边界 |
|---|---|---|---|---|---|---|
| V-01 | AC-01，名字归属 | 带 `shell.host/1` 的脚本调用 `system`；另备不带能力位、以及脚本自定义 `fn system` 两个变体 | 普通 Auto 编译入口 | 带能力位的解析为宿主 import；不带的得 `source` 诊断；自定义的按用户函数走 | 编译产物里的宿主 import 符号；两个变体的诊断或调用结果 | 六个内建各一遍 |
| V-02 | AC-02，文本往返 | 脚本 `print(system("echo hi"))`，假宿主返回 `hi\n`、状态 0 | `run_shell_script`，假宿主 | console 为 `hi\n`；`system_status()` 得 0 | console 捕获字节 | ASCII |
| V-03 | AC-02，多字节往返 | 假宿主返回含中文与 emoji 的 UTF-8 | 同上 | console 的字节逐一相等 | 字节比较 | 不含非法 UTF-8 |
| V-04 | AC-03，拒绝不被吞 | 假宿主返回 `Denied("policy: blocked")` | 同上 | `AceOutcome::Diagnostic`，消息含 `policy: blocked`；stdout 为空；假宿主的调用计数停在 1 | 结局与调用序列 | 单次拒绝 |
| V-05 | AC-03，超限 | 假宿主返回 1 MiB 加 1 字节；另交回 70,000 个节点的记录 JSON | 车道执行与 av-core 单元 | 都是 `Resource`；console 无截断输出 | 结局 | stdout 超限与记录节点超限 |
| V-06 | AC-04，宿主值的释放与预算 | 脚本持有三份 3000 条记录与两份 100 KiB 文本后结束；另备持有量远超活槽位预算的脚本 | 车道执行；带计数分配器的独立测试二进制 | 运行结束后存活字节回落到运行前；超过预算得 `Resource { SlotBytes }`；arena 账本闭合 | 计数分配器的前后对比、结局、arena 事件 | 脱离账本的文本不计入活槽位字节 |
| V-07 | AC-04，回调后的取消 | 假宿主在 `run` 内部把请求的取消标志置位，脚本其后还有一次 `system` 与一次 `print` | `run_shell_script`，带标志的请求 | `AceOutcome::Cancelled`；取消后的 `system` 没有到达宿主；`print` 没有输出 | 结局、console 字节数、调用序列 | 标志在回调内置位 |
| V-08 | AC-05，console 与回调同跑 | 脚本先 `print` 再 `system` 再 `print` | 同上 | 两段打印与回调结果都在 console | console 捕获 | 单流 |
| V-09 | AC-05，重入 | 假宿主在 `run` 里再次调用 `run_shell_script` | 同上 | 内层在入口即得 `host.reentry` 的具名拒绝；外层照常结束 | 内层报告 | 单层重入；回调在途时直接触达内建得 `host.reentry` 由 av-core 的守卫用例保证（T-05 补，见 §8） |
| V-10 | AC-05，导出与退出 | `export("K","V")`；`exit(3)` | 同上 | 假宿主收到键值且得 0；`av.exit`，消息含 3 | 调用记录、结局 | — |
| V-11 | AC-02，记录访问 | 假宿主对 `shell_query` 返回两条记录的 JSON | 同上 | 脚本 `rows[0].name + ":" + rows[1].name` 得 `a.txt:b.txt` | console 捕获 | 两条同形记录 |
| V-12 | AC-02，空查询 | 假宿主返回 `[]` | 同上 | 脚本照常结束，退出 0 | 结局 | 不测缺成员 |
| V-13 | AC-01，既有车道不受影响 | 不带 `shell.host/1` 的既有用例 | `cargo t ace-av`、`ace-source`、`ace-host`、`ace-facade` | 全部照常通过 | 固定组结果 | 既有用例。实测这四组在基线上各有既有红，通过条件按「相对基线零变化」核对，明细见 §8 的 T-05 记录 |
| V-14 | AC-06，仓外消费者 | 仓外 consumer 仅依赖两个公开 crate，以真实宿主（真进程、真目录、按名拒绝的规则，`query` 覆写）跑试点脚本 | `plan-artifacts/plan-1150/` 下的 consumer | 输出与 V-02、V-11 一致；另加一条宿主拒绝的反例；跑完不留目录 | consumer 输出 | Windows x64 |
| V-15 | AC-05，`shell_run` 的输出 | 脚本 `print("before")`、`shell_run("noisy")`（宿主交回 stdout `out\n`、stderr `err\n`）、打印返回值 | 车道执行与桥 | console 的 stdout 为 `before\nout\n0\n`，stderr 为 `err\n` | console 捕获 | 先 stdout 后 stderr，不修整 |
| V-16 | AC-05，console 的拒绝在派发之前 | 脚本先 `system("side-effect")` 再打印，请求不选 console；另一版先 `shell_run` 再赋值；对照是只 `export` 的脚本 | 桥 | 前两者 `ace.console/required` 且宿主零调用；对照成功 | 结局、调用序列 | — |
| V-17 | AC-05，请求字段的具名拒绝 | `grants` 非空；`provider` 为某个名字 | 桥 | `ace.grant/unsupported`、`ace.provider/unsupported` | 结局 | — |
| V-18 | AC-05，挂载的作用域 | 闭包式挂载下：调用结束后再触达内建；回调在途时再触达宿主；回调 panic 之后 | av-core 单元 | 调用结束后不再挂载；在途时得 `host.reentry`；panic 后标志与挂载都已复位 | `attached()`、`inside_host_call()`、内层结果 | API 不暴露作用域对象，乱序释放与遗忘无从发生 |
| V-19 | AC-02，小栈上的编译 | 在 1 MiB 栈的线程上经桥运行含三层成员读链的脚本 | 桥 | 编译成功并正常运行，线程正常返回 | 线程的返回值 | 前端在 VM 栈线程上进行 |
| V-20 | AC-02，`query` 的两条路径 | 只实现 `run` 的宿主（stdout 即 JSON）；覆写 `query` 的宿主 | av-core 单元与桥 | 前者默认从 stdout 取，恰一次 `run`；后者走 `query`，不调 `run` | 调用序列、console | — |
| V-21 | AC-05，默认 `query` 之后的退出码 | 只实现 `run` 的宿主：`shell_query("fail")` 之后读 `system_status()`；对照 `shell_run("fail")` 之后 | 桥与 av-core 单元 | 都得那条命令的退出码 3 | console、结局 | — |
| V-22 | AC-05，覆写的回退 | 覆写 `query` 的宿主只对一条命令走结构化路径，其余以 `query_from_run` 回退 | 桥 | 两类命令都成功；回退的命令恰走一次 `run`，其退出码经 `system_status()` 可读；不发生递归 | 调用序列、console、结局 | — |

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | 六个内建在带 `shell.host/1` 时解析为宿主 import；不带能力位时不参与解析；脚本自定义的同名函数优先（V-01、V-13） |
| AC-02 | work | `system()` 返回与宿主 stdout 逐字节相同的文本并去掉末尾换行；`shell_query()` 返回的记录可按下标和字段名访问；空查询成功（V-02、V-03、V-11、V-12） |
| AC-03 | work | 宿主拒绝成为带诊断文本的运行错误，该次运行里宿主不再被调用；文本或记录任一超限都是具名的资源拒绝，不是截断成功，也不改写成文本错误（V-04、V-05） |
| AC-04 | work | 运行结束时宿主值占用的内存回落到运行前，arena 账本闭合，超过活槽位预算是具名的资源拒绝；回调返回后执行器观察取消标志，后续宿主调用不再派发（V-06、V-07） |
| AC-05 | work | `run_shell_script` 的签名不含 ACE 内部类型；console 与回调可同跑，`shell_run` 捕获的流进入 console 捕获；任何拒绝都发生在宿主回调之前；重入具名拒绝；挂载不暴露可乱序释放的作用域对象；导出与退出可用；在 1 MiB 的调用方栈上可调用；默认 `query` 之后 `system_status()` 如实，覆写可以回退（V-08～V-10、V-15～V-22） |
| AC-06 | review | 独立重放 V-01～V-22，核对 AC-01～05、SD-01、SD-02 与实现一致；未改 `HostCall` 与 MIR/ABC |
| AC-07 | merge | 规范落盘并合入 master；工作树经 wt-guard 清理；auto-shell PLAN-084 收到可定位的交付提交与接口说明 |

## 8. 执行步骤

着手实施时，先在当前工具的 TODO 面板登记这些任务 ID。实施工作树 `D:/autostack/.wt/lang-1150/auto-lang`，分支 `plan-1150-dev`（2026-11-28 已建，基面 master@`65e3fbd90`，组内 auto-down 兄弟为只读依赖）。证据放 `D:/autostack/plan-artifacts/plan-1150/`。

- [x] T-01 核实机制并冻结设计
  - owner_stage: work。核实第 1 版的六条假设，结果与三个改变设计的发现见 §4 的 T-01 记录。原定的「两条有界探针」里的会话文本一项改为读源码：参考会话的变量携带是文本式的，求值前把值作为字面量写进前导，所以只支持 int/bool；会话执行不接 console、后端或授权。这留给 Design 62 的阶段 2。关联 AC-01。
- [x] T-02 建立 shell.host/1 内建目录与执行分派
  - 2026-11-28 独立终审 `needs_fix` 后重开：R-01（`shell_run` 的流被丢弃）、R-02（arena 归属声明不成立）、R-03（记录超限的结局类别）、R-06（挂载作用域的内存安全）落在这里；原完成记录保留在下面。
  - **返修（2026-11-28，`64675e53e`、`d34f0a940`）**：
    - R-01：`shell_run` 不再丢弃捕获的流。`dispatch` 以 `ShellOutcome::Through { status, stdout, stderr }` 交回，执行器经 `write_console_output` 写进 console——同一个 console 宿主、与 `print` 同一套预算（每次调用 64 KiB 一块、每次运行 1 MiB、每字节一步指令、取消与墙钟），先 stdout 后 stderr，不修整。带 `auto.shell.run.v1` 的模块因此计入 `needs_console`。
    - R-03：`QUERY` 臂不再把解析器的 `HostError::Resource` 改写成文本错误；记录的 JSON 文本超过 1 MiB 同样是 `Resource`。非 JSON 的应答得带符号的具名失败 `<symbol>: records are not valid JSON: …`。
    - R-02：§5.3 与 §5.5 的「记录列表由来宾 arena 拥有」改为实测机制。V-06 改为 `v06_host_values_are_bounded_by_the_live_slot_budget`（持有十二份 3000 条记录的脚本得 `Resource { SlotBytes }`，arena 账本闭合），新增测试二进制 `tests/p1150_release.rs`（计数分配器：持有约 1 MiB 宿主值的运行，峰值不低于 1 MiB，结束后存活不超过 64 KiB，三轮）。
    - R-06：`attach` 与 `attach_borrowed` 换成 `with_host(Option<SharedHost>, body)` 与 `with_borrowed_host(&mut dyn ShellHostProvider, body)`，把运行放在闭包里，挂载随调用结束（含 panic 展开）；不再有可被乱序释放或遗忘的作用域对象。单测覆盖调用结束后不再挂载、回调在途得 `host.reentry`、回调 panic 后标志与挂载复位。
    - `ShellHostProvider` 增加默认方法 `query(cmd) -> String`（默认取 `run` 的 stdout），有结构化查询路径的宿主覆写它。这是为 auto-shell PLAN-084 的 T-02 补的：同一条命令，`system` 要纯文本、`shell_query` 要 JSON，单一入口无法兼顾。
    - 规范 SD-01 的对应行已改（`94464f86f`）。
  - owner_stage: work。依赖 T-01。在前端新增目录与裸名拦截，在降级侧生成宿主 import 声明，在 `av-core` 新增准入与分派模块并接进 `av.rs` 的 `PlatformCall` 分支；用例以假宿主落地。兑现 AC-01、AC-03、AC-04。
  - 2026-11-28 完成。提交 `50b86c1c4`（执行器侧）、`969ff74d3`（前端与降级）、`ac6dc5db7`（17 条永久用例与重入守卫）。宿主对象经线程局部的按次挂载作用域带进执行状态，不改任何运行入口的签名。关闭条件已满足：经普通 Auto 车道运行的脚本调用 `system` 拿到文本；取消与拒绝两条反例在车道层可重放（`cargo test -p ace-av --test conformance plan1150`，17 通过，0.10s）。
  - 实施中的两处更正：适配器给内建生成编号时本族须用全名，否则同模块两个内建撞号；`exit` 的 Unit 结果沿控件内建惯例在 import 签名里记为 `I32`。
- [x] T-03 确认普通 Auto 车道的记录访问
  - owner_stage: work。依赖 T-02。
  - 2026-11-28 完成，答案是**能**：普通 Auto 的纯源码入口里，`shell_query` 返回的 Dyn 可以 `rows[0].name`。试点脚本原文经该车道得 `a.txt:b.txt`，宿主按序收到两次调用，arena 账本闭合（用例 `v11_records_from_shell_query_read_by_index_and_field`）。V-11、V-12 与 V-02、V-03 均已落地。兑现 AC-02。
- [x] T-04 实现公开桥
  - 2026-11-28 第二轮终审 `needs_fix` 后再次重开：R-14（默认 `query` 之后 `system_status()` 不再反映那条命令的退出码，是返修引入的回归）、R-13（`query` 的默认实现无法从覆写里调用，自然回退写法无限递归）。
  - **第二轮返修（2026-11-28，`2c4c98bd8`、规范 `17f6254f9`）**：
    - R-14：退出码改由宿主报告。`ShellHost` 增加 `last_status()`，桥原样转发，不再自己从 `run` 的结果里记——`query` 的路径同样会执行命令。V-21：只实现 `run` 的宿主，`shell_query("jfail")` 之后 `system_status()` 得 3，与 `shell_run("fail")` 之后的 3 一致；av-core 单元另有默认 `query` 之后状态如实的一条。
    - R-13：默认实现有了名字。`query` 的默认转调 `query_from_run(cmd)`，覆写只对一部分命令走结构化路径时以 `self.query_from_run(cmd)` 回退。V-22：拆分宿主对 `dir /b` 回退，恰走一次 `run`，退出码可读。仓外消费者的回退分支改成同一写法，并加一条回退腿。
    - R-17：前端线程起不来或 panic 报 `HostFailure { code: "ace.executor/infra" }`，与同码在别处的类别一致。
    - 规范 SD-01 按备注订正（R-15、R-18、R-19、R-21）：约 90 级的成员链边界、缺省预算下指令步数先耗尽、文本在运行期没有总量上限、借用挂载遮蔽嵌套的共享挂载。
  - 2026-11-28 独立终审 `needs_fix` 后重开：R-01（`shell_run` 的输出去向）、R-04（`console=false` 的拒绝在派发之后）、R-05（`grants`、`provider` 被静默忽略）、R-07（1 MiB 主线程上的编译期栈溢出）落在这里；原完成记录保留在下面。
  - **返修（2026-11-28，`3421816c1`）**：
    - R-04：console 的拒绝改到运行之前。降级后静态看模块的宿主 import：带 console 能力位或 `auto.shell.run.v1` 而请求未选 console，即 `ace.console/required`，宿主零调用；原先运行后的检查删除。只与宿主往来、不写 console 的脚本不需要 console 车道。
    - R-05：`grants` 非空得 `ace.grant/unsupported`，`provider` 得 `ace.provider/unsupported`。
    - R-07：前端（编译、实例化、降级、校验）放到 `vm_thread_stack_size()` 的线程上（缺省 16 MiB），执行留在调用方线程。新增用例在 1 MiB 的线程上经桥运行 `rows[0].a.b.c` 脚本。
    - `ShellHost` 增加 `query`（默认取 `run` 的 stdout），桥原样转发；`v10` 的退出码断言改为精确消息。
  - owner_stage: work。依赖 T-03。
  - 2026-11-28 完成。提交 `782337944`：`shell_bridge.rs` 的 `ShellHost`、`ShellRun`、`ShellHostError`、`run_shell_script`；用例 `crates/auto-lang-ace-host/tests/p1150_shell_bridge.rs` 8 条，是仓内永久的嵌入 fixture。`cargo test -p auto-lang-ace-host --test p1150_shell_bridge` 8 通过，0.07s。兑现 AC-03、AC-05。
  - 实施中的更正：av-core 增加 `attach_borrowed`，桥用带借用期的挂载作用域，不需要裸指针或 `Arc`；宿主回调里再起的运行在桥的入口即被 `host.reentry` 拒绝（V-09）。
- [x] T-05 跑固定组并准备消费者验证
  - **第二次返修后完成（2026-11-28，`17f6254f9`）**：五个固定组相对基面零回归，47 条新用例全绿，仓外消费者三腿通过；见第三轮记录。
  - 2026-11-28 第二轮终审后再次重开：R-13、R-14 的返修会产生新的冻结提交，证据要在它上面重新成立。
  - **返修后完成（2026-11-28，`d34f0a940`）**：五个固定组相对基面零回归，本计划的 44 条新用例全绿，仓外消费者在新接口上通过；明细见下面的第二轮记录。
  - 2026-11-28 独立终审 `needs_fix` 后重开：返修会产生新的冻结提交，固定组、基线对照的结论与仓外消费者的证据都要在新提交上重新成立；下面的「T-05 记录」是 `0cd4f1dbc` 那一轮的事实，保留作历史，返修后补新的一轮。
  - owner_stage: work。依赖 T-04。跑 `cargo t ace-av`、`ace-source`、`ace-host`、`ace-facade`，降级器有改动，另加 `ace-lowering`；在证据目录建仓外 consumer 跑 V-14。起草 SD-01、SD-02。兑现 AC-01～05 的最终证据。
  - 2026-11-28 完成。冻结提交 `402d56d4b`，测试证据绑定 `0cd4f1dbc`（其后只有一条改规范的提交，代码树相同）。五个固定组相对基面零回归，本计划新增的 30 条用例全绿；四个组里各有基线既有的红灯，逐条形状、基线对照、V-14 的仓外消费者与逐条耗时见下文「T-05 记录」。SD-01、SD-02 已落在 `m2-host.md` 与 `m2-os-apps.md`。
  - 本步里改了两处：绑定层的 Shell 透传分支补上能力位门（`f8978fef0`），av-core 的重入守卫补上直接用例（`0cd4f1dbc`）；详见记录。
- [x] T-06 独立复审
  - 2026-11-28 完成，三轮。首轮 `needs_fix`（R-01～R-07），返修后第二轮 `needs_fix`（R-13、R-14 与七条备注），再次返修后第三轮 `pass`：第 3 版，冻结提交 `17f6254f9`。三份回执在 §9。
  - owner_stage: review。基于冻结提交重放 V-01～V-22，核对 AC-01～05 与 SD-01、SD-02，并确认没有指令形状的改动。兑现 AC-06。
- [x] T-07 合入与交接
  - owner_stage: merge。规范落盘，按 `AGENTS.md` §5 合入 master，wt-guard 后清树，向 auto-shell PLAN-084 交付提交号与接口说明。兑现 AC-07。
  - 2026-11-28 完成。交付提交 `f217fe68e`（快进合入，无合并提交）；规范落盘并核对哈希；本文件移入 `archive/`，指向它的链接已改到归档路径；工作树与分支的清理见 §9 末尾的收据。
  - **交接给 auto-shell PLAN-084**（T-02 余下部分据此实现宿主）：
    - 入口：`auto_lang_ace_host::shell_bridge::run_shell_script(&AceRequest, &mut dyn ShellHost) -> AceRunReport`，crate 根没有再导出。脚本按普通 Auto 源码编译，顶层语句就是脚本体。
    - `ShellHost` 四个方法：`run(cmd) -> Result<ShellRun{status, stdout, stderr}, ShellHostError>`（`system` 取 stdout；`shell_run` 取两条流与退出码，流由执行器写进 console 捕获、按程序顺序，宿主自己不打印）；`last_status() -> i32`（必需方法；`system_status()` 原样返回它，`run` 与 `query` 两条路径执行的命令都算；不关心退出码的宿主可以恒返回 0）；`query(cmd) -> Result<String, ShellHostError>`（`shell_query` 交回记录的 JSON；默认是 `query_from_run(cmd)`，取 `run` 的 stdout；有结构化查询路径的宿主覆写它，只对一部分命令走结构化路径的以 `self.query_from_run(cmd)` 回退——**在覆写里写 `ShellHost::query(self, cmd)` 会解析回覆写本身，无限递归直至进程中止，只有文档拦着**）；`export(k, v)`。
    - `AceRequest`：`console` 是 console 的唯一授权来源，`grants` 必须为空，`provider`、argv、stdin 文本、非默认入口、额外能力位都会被具名拒绝，且都发生在任何宿主回调之前。前端在标准 VM 栈的线程上编译（缺省 16 MiB，约 90 级成员链以内），执行在调用方线程，ash 可以在 1 MiB 的主线程上调用。
    - `exit(code)` 是 `HostFailure { code: "av.exit", message: "process exit requested: <code>" }`，CLI 自己解析退出码。

### T-05 记录（第一轮，2026-11-28，工作树 `plan-1150-dev` @ `402d56d4b`）

以下是独立终审之前那一轮的事实，原样保留作历史；返修后的那一轮见本节末尾的第二轮记录。

**固定组**。驱动是 `scripts/fixed-tests.py`：先 `--prepare-only`，再 `--run-prepared <清单> --out …`，组为 `ace-facade ace-lowering ace-av ace-source ace-host`。清单按 HEAD 与源码内容绑定，每换一次提交都要重新准备。占用检查：每次启动前都看过进程，机器上没有别的 cargo/nextest 在跑（CPU 10%～22%，空闲内存约 14 GB）；另一个会话在跑 auto-reader 的产品门禁（playwright 与 vite），与构建无关，没有等待。

| 测试模块/实际范围 | 结果与执行/排除数 | 准备/构建 | 发现 | 测试 | 清理 | 总墙钟 |
|---|---|---|---|---|---|---|
| `ace-lowering` | 通过：执行 9，排除 0 | 五组合计 723s，未按组拆分 | 未单独计时 | nextest 0.10s（进程 1.7s） | 驱动无单独清理阶段 | 计入驱动总计 202s |
| `ace-facade` | 退出码 100：执行 108，通过 107，红 1（基线既有） | 同上 | 未单独计时 | nextest 2.9s（进程 36.8s） | 同上 | 同上 |
| `ace-av` | 退出码 100：执行 1881，通过 1866，红 15（基线既有），跳过 33 | 同上 | 未单独计时 | nextest 51.7s（进程 56.6s） | 同上 | 同上 |
| `ace-source` | 退出码 100：执行 1151，通过 1149，红 2（基线既有），跳过 1 | 同上 | 未单独计时 | nextest 9.5s（进程 12.1s） | 同上 | 同上 |
| `ace-host` | 退出码 100：执行 145，通过 134，红 11（基线既有），跳过 41 | 同上 | 未单独计时 | nextest 47.9s（进程 50.0s） | 同上 | 同上 |

进程墙钟与 nextest 墙钟之差是解包归档，没有单独计时。跳过的用例是各组原有的 ignore 条件，本计划没有改动。清单 `7705b722b0f751fd`；收据 `plan-artifacts/plan-1150/t05-groups-0cd4f1dbc/results.json`，sha256 前 16 位 `dd2fd8da32e0369d`。

**基线对照**。把工作树内容（索引与文件）临时还原到基面 `65e3fbd90`，用同一个驱动跑四个红组，跑完还原 HEAD 并确认干净。清单 `6aa1a0b97f6821c1`，准备 753s，运行 209s；基线上 `ace-facade` 100 条、`ace-av` 1863 条、`ace-source` 1147 条、`ace-host` 145 条。逐条原子比对：**HEAD 红而基线绿的为 0 条**，上表的红灯在基线上逐条同样红；四个对照组里只在 HEAD 出现的原子是本计划当时新增的 30 条用例，全绿（若把没有基线对照的 `ace-lowering` 组也算上，只在 HEAD 出现的原子是 39 条，其中 9 条属于该组）。收据 `t05-groups-base/results.json`，sha256 前 16 位 `f1b63ccc75fb7a60`。

同一批代码上此前跑过一轮（`74dc05c37`，清单 `3bffcaff4eef1801`，运行 206s，收据 `t05-groups/results.json`，sha256 前 16 位 `436c4247a0a3c335`）：红灯 31 条。比最终轮多出的 2 条是 `ace-host` 的 `cte_probe_corpus_executes_green`（报 `request wall clock 13383ms exceeded the 10000ms cumulative limit`）与 `mir_native_rounds_failure_liveness_and_caps`（报 `mn rounds session exceeded the session wall`）；它们在基线上也红、在最终轮绿，是负载下的墙钟抖动。

**基线既有红 29 条**，按报错形状分类，都不经过本计划改动的路径。归属留给主线的批量回归，不在本计划修：

- 准备缺失 21 条。`ace-av` 的 `c_provider_1125` 8 条报 `parity1093_c closure missing (run the av-providers prepare lane)`，`py_lane_probe_1094` 7 条报 `py.descriptor.json` 不存在；`ace-host` 的 `governance::v04`～`v08` 与 `first_wave_suite_runs_green_with_d_values` 共 6 条报 `AC_AV_CASE_WORKER points at a missing file … target/release/av-worker.exe`。它们依赖别的准备车道或 release 产物，冷工作树里没有。
- 主线上过期的基线 8 条。`ace-facade` 的 `p969_t02_console_lane_grants_and_capture` 末段仍断言 `d_helper` 入口得 `lower.entry`，而降级器自 PLAN-982 起对 console 面放行具名入口，实际得 `Success { value: I32(1), steps: 2 }`。`ace-source` 的 `packages_reject_private_access_const_assign_store_export_and_templates` 在 `use lib.x.f.g` 上期望 `source.module-path`、得 `source.module-missing`；`age_package_legacy_list_default_types_match_their_elements` 是 AGE legacy list 的默认类型。`ace-host` 的 `document_base_cli_list_and_migration_inventory_complete` 报文档行 97≠68；`av_source_inventory_denominators_replayable` 扫描的示例 `examples/ui/015-notes/src/front/app.at` 已被 `33c3f60a3` 移走；`a2r_hir_first_case_green` 报 `a2x_runtime.rs` 生成字节差，`a2r_hir_worker_credential_pin` 要求同一个 a2r-hir 用例在正确指纹下全绿，连带红；`abi_recipe_binding_exclusivity` 报 `unknown ABI leg "z"`。

**V-14 仓外消费者**。`plan-artifacts/plan-1150/consumer` 只经 `auto-lang-core` 与 `auto-lang-ace-host` 两个公开 crate 的 path 依赖嵌入，依赖指向本工作树；`src/main.rs` sha256 前 16 位 `74c1be2db8397367`，`Cargo.toml` `5d71127258f427b9`。宿主是真的：`system()` 经 `cmd /C` 起进程并捕获输出，`shell_query("ls | sort .name")` 读真实目录，另有一条按命令名拒绝的规则。在 `0cd4f1dbc` 上重建（`cargo build --locked --offline`，退出 0，24s）后运行，退出 0，0.2s：

```text
p1150 pilot PASS outcome=Success { value: Unit, steps: 241 } stdout="a.txt:b.txt\nmarker\n" stderr_empty=true
p1150 deny PASS outcome=Diagnostic { stage: "run", code: "av.error", message: "shell.denied: policy: `echo marker` is not allowed here", span: Some(AceSpan { start: 96, end: 117 }) } stdout="a.txt:b.txt\n"
```

拒绝腿里 `shell_query` 照常交回记录，`system("echo marker")` 被策略拒绝，拒绝之前的打印已捕获、之后的没有（「拒绝后宿主不再被调用」由车道与桥的 V-04 用例压，消费者脚本在拒绝之后没有别的宿主调用）。日志 `t05-consumer-0cd4f1dbc.log`，sha256 前 16 位 `6ca1efbe83d3b459`。

**本步里的两处更正**：

1. 绑定层的透传分支没有按能力位设门。`packages/binding.rs` 里为 Shell 宿主内建加的分支是无条件的：能力位关闭时，包体里未定义的 `exit(3)`、`system("echo hi")` 不再由绑定层以 `source.module-symbol: unknown function` 拒绝，而是漏到 resolver 换一种诊断。固定组里没有用例压这条路，对照没有显出来；读调用链时发现，先写用例看到红（`bind_packages_auto` 返回 `Ok`），再给分支加上与 resolver 相同的能力位门，用例转绿（`f8978fef0`）。规范「名字归属」行随之写明各面的未解析诊断（`3df9ba9b4`）。
2. V-09 的覆盖声明比事实宽。§6 原写「由车道用例与守卫保证」，但车道层没有任何重入用例，只有桥层的 `v09_…`。补一条 av-core 单元用例直接压 `with_host` 的守卫（`0cd4f1dbc`），§6 的表述同步订正。

**流程上的返工**，都没有影响结论：`--run-prepared` 必须带 `--out`，第一次调用 0.15s 即退；对照脚本把变量命名为 `GROUPS`（bash 的特殊数组），组名被展开成组 ID；准备与运行之间提交了一个只改规范的提交（`74dc05c37`），清单因 HEAD 变化失效，重新准备 23s（零编译）；加守卫用例之前停掉过一次重跑，遗留的租约由驱动的 `_reclaim_dead_lease` 自动回收。

**新增用例 30 条**，均为 debug/test 配置、增量构建，秒数取自最终轮 nextest 的单条墙钟（含用例内的准备与清理）：

| 新用例 | 行为与判据 | 配置 | 实际秒数 | 结果/≤10s 门 |
|---|---|---|---|---|
| `ace-av::conformance plan1150_shell_host::v01_shell_names_resolve_to_host_imports_when_requested` | 带能力位时 `system` 解析为宿主 import，模块的 `host_imports` 含 `auto.shell.system.v1` | test | 0.070 | 通过 |
| `…::v01_shell_names_stay_unresolved_without_the_capability` | 不带能力位时编译得具名源诊断 `no function named \`system\`` | test | 0.070 | 通过 |
| `…::v01_the_scripts_own_function_wins_over_the_builtin` | 脚本自定义 `fn system` 优先：打印 `mine`，宿主调用序列为空 | test | 0.066 | 通过 |
| `…::v01_a_wrong_argument_type_is_a_named_diagnostic` | `system(42)` 无重载：诊断含 `has no overload` | test | 0.069 | 通过 |
| `…::v02_system_returns_stdout_without_the_trailing_newline` | `system` 的返回去掉末尾换行：console 得 `echo marker-out\n`，宿主收到 `echo marker` | test | 0.062 | 通过 |
| `…::v03_multi_byte_text_round_trips` | 中文与 emoji 逐字节往返：`中文😀-out\n7\n` | test | 0.127 | 通过 |
| `…::v04_a_host_denial_ends_the_run_with_the_hosts_text` | 宿主拒绝成为 `Error { message: "policy: blocked", span }`；之前的打印在、之后的没有；宿主只被调一次 | test | 0.134 | 通过 |
| `…::v05_over_the_text_budget_is_a_resource_denial` | 宿主返回 1 MiB 加 1 字节：`Resource`，console 为空 | test | 0.126 | 通过 |
| `…::v06_the_record_list_is_owned_by_the_guest_arena` | 十次 `system` 加一次 `shell_query` 后 arena 分配与释放逐条相抵、存活 0，且确有分配 | test | 0.119 | 通过 |
| `…::v07_a_cancel_raised_inside_the_callback_stops_the_next_dispatch` | 回调内置位取消：结局 `Cancelled`，第二个内建没有到达宿主，其后的打印无输出 | test | 0.098 | 通过 |
| `…::v08_console_and_callbacks_share_one_run` | 打印与回调同一次运行按源码顺序：`a\necho marker-out\nb\n` | test | 0.085 | 通过 |
| `…::v10_export_reaches_the_host_and_status_reads_back` | `export("K","V")` 到达宿主并返回 0；`system_status()` 读回上次的 3 | test | 0.079 | 通过 |
| `…::v10_exit_ends_the_evaluation_with_the_code` | `exit(3)`：结局 `Exit { code: 3 }`，其后的打印无输出 | test | 0.083 | 通过 |
| `…::v11_records_from_shell_query_read_by_index_and_field` | 试点脚本原文：`rows[0].name` 等可读，输出 `a.txt:b.txt\necho marker-out\n`，调用序列两条，arena 闭合 | test | 0.079 | 通过 |
| `…::v12_an_empty_query_is_an_empty_list` | 宿主交回 `[]`：脚本照常结束并打印 `ok` | test | 0.088 | 通过 |
| `…::shell_run_returns_the_status` | `shell_run` 报出宿主自己打印那次运行的退出码 3 | test | 0.079 | 通过 |
| `…::without_an_attached_host_the_builtin_fails_closed` | 没有挂载宿主：具名 `Error`（含 `no host attached`），console 为空 | test | 0.087 | 通过 |
| `ace-av-core` 单元 `shell_host::tests::a_shell_host_call_from_inside_a_host_callback_is_refused_by_name` | 回调在途时再次触达宿主：内层得 `host.reentry` 且宿主没有被再次调用，外层不受影响，标志在结束后清零 | test | 0.028 | 通过 |
| `auto-lang-ace-host::p1150_shell_bridge v08_console_and_callbacks_share_one_run` | 经公开桥：打印与回调同一次运行；`engine` 为 `av` | test | 0.084 | 通过 |
| `…::v11_the_pilot_script_runs_through_the_public_entry` | 经公开桥跑试点脚本原文：输出与调用序列同车道用例 | test | 0.077 | 通过 |
| `…::v04_a_host_denial_is_the_runs_diagnostic` | 经公开桥：宿主拒绝是 `run/av.error`，消息 `shell.denied: policy: blocked`；宿主只被调一次 | test | 0.068 | 通过 |
| `…::v07_the_requests_cancel_flag_ends_the_run` | 请求自带的取消标志在回调内置位：`Cancelled`，第二个内建没有到达宿主 | test | 0.179 | 通过 |
| `…::v09_a_nested_run_from_a_host_callback_is_refused_by_name` | 宿主回调里再起一次运行：内层报告含 `host.reentry`，外层照常结束 | test | 0.171 | 通过 |
| `…::v10_export_reaches_the_host_and_exit_carries_the_code` | `export` 到达宿主；`exit(3)` 是 `HostFailure { code: "av.exit" }`，消息含 3 | test | 0.062 | 通过 |
| `…::unsupported_request_inputs_are_refused_by_name` | argv、stdin 文本、非默认入口、额外能力位各得具名拒绝；不带 console 授权打印得 `ace.console/required`；宿主零调用 | test | 0.145 | 通过 |
| `…::a_source_error_is_reported_before_anything_runs` | 源错误以自己的阶段报告（消息含未知函数名），宿主零调用 | test | 0.154 | 通过 |
| `ace-core` 单元 `source::shell_ops::tests::catalog_lists_six_fixed_symbols` | 目录恰有六个内建，符号与能力位固定 | test | 0.017 | 通过 |
| `…::bare_names_are_exactly_the_catalog` | 裸名判定与目录一一对应 | test | 0.025 | 通过 |
| `…::overload_selection_admits_both_text_values` | 两种文本值类型都选得到重载 | test | 0.017 | 通过 |
| `ace-core` 单元 `source::packages::binding::tests::shell_host_bare_calls_in_a_package_body_follow_the_capability` | 包面：能力位关闭时未定义的 `exit`、`system` 仍是绑定层的 `source.module-symbol`；打开时透传给 resolver（绑定成功） | test | 0.083 | 通过 |

最长 0.179s。日常用例不调 rustc：这些用例只走进程内的编译器前端、降级器与执行器，或调用已构建好的库。

**V 与 AC 的证据对应**：V-01 → 四条 `v01_*` 加绑定层用例；V-02 → `v02_*` 与桥的 `v11_*`；V-03 → `v03_*`；V-04 → 车道与桥的 `v04_*`；V-05 → `v05_*`；V-06 → `v06_*`；V-07 → 车道与桥的 `v07_*`；V-08 → 两处 `v08_*`；V-09 → 桥的 `v09_*` 与 av-core 守卫用例；V-10 → 车道两条 `v10_*` 与桥的 `v10_*`；V-11、V-12 → 车道 `v11_*`、`v12_*`；V-13 → 上面的固定组与基线对照；V-14 → 仓外消费者。AC-01 由 V-01、V-13 兑现，AC-02 由 V-02、V-03、V-11、V-12，AC-03 由 V-04、V-05，AC-04 由 V-06、V-07，AC-05 由 V-08～V-10。

### T-05 记录（第二轮，返修后，2026-11-28，工作树 `plan-1150-dev` @ `d34f0a940`）

返修提交：`64675e53e`（执行器侧，R-01、R-02、R-03、R-06 与 `query`）、`3421816c1`（公开桥，R-01、R-04、R-05、R-07）、`94464f86f`（规范 SD-01）、`d34f0a940`（补两条用例）。以下都是在这个提交上的事实；第一轮的记录原样保留在前面。

**固定组**。驱动与命令同第一轮（`scripts/fixed-tests.py`，`--prepare-only` 后 `--run-prepared`，组为 `ace-facade ace-lowering ace-av ace-source ace-host`）。占用检查：启动前机器上没有别的 cargo/nextest，CPU 79% 来自其他会话的非 Rust 任务，空闲内存 14.6 GB，没有等待。此前两次启动在本会话里主动停掉（一次为加两条用例，一次为加守卫用例），遗留的租约由驱动的 `_reclaim_dead_lease` 回收。

| 测试模块/实际范围 | 结果与执行/排除数 | 准备/构建 | 发现 | 测试 | 清理 | 总墙钟 |
|---|---|---|---|---|---|---|
| `ace-lowering` | 通过：执行 9，排除 0 | 五组合计 426s，未按组拆分 | 未单独计时 | nextest 0.08s（进程 1.6s） | 驱动无单独清理阶段 | 计入驱动总计 215s |
| `ace-facade` | 退出码 100：执行 112，通过 111，红 1（基线既有） | 同上 | 未单独计时 | nextest 3.1s（进程 36.1s） | 同上 | 同上 |
| `ace-av` | 退出码 100：执行 1891，通过 1876，红 15（基线既有），跳过 33 | 同上 | 未单独计时 | nextest 63.2s（进程 68.6s） | 同上 | 同上 |
| `ace-source` | 退出码 100：执行 1151，通过 1149，红 2（基线既有），跳过 1 | 同上 | 未单独计时 | nextest 9.1s（进程 11.6s） | 同上 | 同上 |
| `ace-host` | 退出码 100：执行 145，通过 133，红 12（基线既有），跳过 41 | 同上 | 未单独计时 | nextest 48.7s（进程 50.6s） | 同上 | 同上 |

清单 `72b1c1458c02c8eb`；收据 `plan-artifacts/plan-1150/t05-groups-d34f0a940/results.json`，sha256 前 16 位 `80ae5df812692169`。

**基线对照**。沿用第一轮的基线收据（`65e3fbd90` 的内容，清单 `6aa1a0b97f6821c1`），与这轮的收据逐原子比对：四个对照组里 **HEAD 红而基线绿的为 0 条**，基线既有的红在 HEAD 上逐条同样红；只在 HEAD 出现的原子共 53 条，其中 44 条是本计划的用例（全绿），9 条属于没有基线对照的 `ace-lowering` 组。这轮的红共 30 条：第一轮列过的 29 条之外，`ace-host` 的 `mir_native_rounds_failure_liveness_and_caps` 这轮仍红，它是第一轮记录过的两条负载抖动之一；另一条 `cte_probe_corpus_executes_green` 这轮是绿的。

**V-14 仓外消费者**。`src/main.rs` 改为经 `query` 覆写走结构化路径，头注释的编号改为 V-14，退出前先离开工作目录再删除（sha256 前 16 位 `02bc06ebccc79046`）。在 `d34f0a940` 上重建（`cargo build --locked --offline`，退出 0，12s，9 个 crate 重编），运行退出 0，0.09s，两腿输出与第一轮逐字相同，跑完不留目录。日志 `t06-consumer-d34f0a940.log`，sha256 前 16 位 `638f71b3db9aeeda`。

**返修期间的定向重放**（每轮都含受影响 crate 的重编）：av-core 单元、车道、释放二进制、前端单元、桥五组，格式化之后的一轮合计 38s，全部通过。新文件经 `rustfmt` 过一遍，`--check` 零差异；被改的既有文件沿周围代码的写法。

**新增用例 44 条**，均为 debug/test 配置、增量构建，秒数取自这轮 nextest 的单条墙钟：

| 新用例 | 行为与判据 | 配置 | 实际秒数 | 结果/≤10s 门 |
|---|---|---|---|---|
| `ace-av-core` 单元 `shell_host::tests::a_shell_host_call_from_inside_a_host_callback_is_refused_by_name` | 回调在途再触达宿主：内层得 `host.reentry`，宿主只跑一次，外层不受影响，调用结束后不再挂载 | test | 0.018 | 通过 |
| `…::the_default_query_is_served_from_captured_stdout` | 默认 `query` 取 `run` 的 stdout 作 JSON，恰一次 `run` | test | 0.019 | 通过 |
| `…::the_default_query_refuses_invalid_utf8` | 默认 `query` 对非 UTF-8 得具名失败 | test | 0.025 | 通过 |
| `…::shell_run_hands_its_streams_to_the_executor` | `shell_run` 把两条流原样交给执行器 | test | 0.028 | 通过 |
| `…::a_query_override_serves_shell_query_without_calling_run` | 覆写 `query` 服务 `shell_query`，不调 `run` | test | 0.022 | 通过 |
| `…::records_over_the_json_budget_are_a_resource_denial` | 70,000 个节点、1 MiB 加 1 字节的 JSON 都是 `Resource`；空白是空列表 | test | 0.063 | 通过 |
| `…::records_that_are_not_json_are_a_named_failure` | 非 JSON 得带符号的具名失败 | test | 0.036 | 通过 |
| `…::a_panicking_callback_leaves_no_flag_or_attachment_behind` | 回调 panic 展开后在途标志与挂载都已复位，下一次触达具名失败 | test | 0.027 | 通过 |
| `ace-av::conformance plan1150_shell_host::v01_shell_names_resolve_to_host_imports_when_requested` | 带能力位时 `system` 解析为宿主 import | test | 0.288 | 通过 |
| `…::v01_shell_names_stay_unresolved_without_the_capability` | 不带能力位得具名源诊断 | test | 0.323 | 通过 |
| `…::v01_the_scripts_own_function_wins_over_the_builtin` | 自定义 `fn system` 优先，宿主零调用 | test | 0.236 | 通过 |
| `…::v01_a_wrong_argument_type_is_a_named_diagnostic` | `system(42)` 无重载 | test | 0.288 | 通过 |
| `…::v02_system_returns_stdout_without_the_trailing_newline` | `system` 去掉末尾换行 | test | 0.309 | 通过 |
| `…::v03_multi_byte_text_round_trips` | 中文与 emoji 逐字节往返 | test | 0.168 | 通过 |
| `…::v04_a_host_denial_ends_the_run_with_the_hosts_text` | 拒绝成为 `Error`，宿主只调一次 | test | 0.165 | 通过 |
| `…::v05_over_the_text_budget_is_a_resource_denial` | 1 MiB 加 1 字节得 `Resource` | test | 0.320 | 通过 |
| `…::v05_records_over_the_json_budget_are_a_resource_denial` | 70,000 个节点的记录得 `Resource`，其后不输出 | test | 0.360 | 通过 |
| `…::v06_host_values_are_bounded_by_the_live_slot_budget` | 持有十二份 3000 条记录得 `Resource { SlotBytes }`；arena 账本闭合 | test | 0.570 | 通过 |
| `…::v07_a_cancel_raised_inside_the_callback_stops_the_next_dispatch` | 回调内置位取消，第二个内建不到达宿主 | test | 0.320 | 通过 |
| `…::v11_records_from_shell_query_read_by_index_and_field` | 试点脚本原文 | test | 0.266 | 通过 |
| `…::v12_an_empty_query_is_an_empty_list` | `[]` 照常结束 | test | 0.266 | 通过 |
| `…::v08_console_and_callbacks_share_one_run` | 打印与回调同一次运行按序，并断言结局 `Success` | test | 0.298 | 通过 |
| `…::v10_export_reaches_the_host_and_status_reads_back` | `export` 与 `system_status()` | test | 0.298 | 通过 |
| `…::v10_exit_ends_the_evaluation_with_the_code` | `exit(3)` | test | 0.298 | 通过 |
| `…::shell_run_writes_its_streams_to_the_console_and_returns_the_status` | console 的 stdout 为 `before\nout\n0\n0\n`、stderr 为 `err\n`，按序、不修整 | test | 0.323 | 通过 |
| `…::shell_run_output_over_the_console_run_budget_is_a_resource_denial` | 600 KiB 加 600 KiB 得 `Resource { ConsoleOutput }` | test | 0.378 | 通过 |
| `…::without_an_attached_host_the_builtin_fails_closed` | 无宿主具名失败 | test | 0.300 | 通过 |
| `ace-av` 测试二进制 `p1150_release` 的 `host_values_are_released_when_the_run_ends` | 计数分配器：持有三份 3000 条记录与两份 100 KiB 文本的运行，峰值不低于 1 MiB，结束后存活不超过 64 KiB，三轮 | test | 0.764 | 通过 |
| `auto-lang-ace-host::p1150_shell_bridge v08_console_and_callbacks_share_one_run` | 经桥同跑 | test | 0.203 | 通过 |
| `…::v11_the_pilot_script_runs_through_the_public_entry` | 经桥跑试点脚本 | test | 0.170 | 通过 |
| `…::v04_a_host_denial_is_the_runs_diagnostic` | 经桥的拒绝 | test | 0.168 | 通过 |
| `…::v07_the_requests_cancel_flag_ends_the_run` | 请求自带的取消标志 | test | 0.156 | 通过 |
| `…::v09_a_nested_run_from_a_host_callback_is_refused_by_name` | 回调内再起运行得 `host.reentry` | test | 0.121 | 通过 |
| `…::v10_export_reaches_the_host_and_exit_carries_the_code` | `export` 到达宿主；`av.exit` 的消息恰为 `process exit requested: 3` | test | 0.148 | 通过 |
| `…::unsupported_request_inputs_are_refused_by_name` | argv、stdin 文本、非默认入口、额外能力位、`grants`、`provider` 各得具名拒绝 | test | 0.037 | 通过 |
| `…::a_console_script_without_the_console_lane_is_refused_before_any_host_call` | 不选 console：`system` 加打印、`shell_run` 都得 `ace.console/required` 且宿主零调用；只 `export` 的对照成功 | test | 0.156 | 通过 |
| `…::shell_run_output_reaches_the_console_report_in_program_order` | console 报告得 `before\nnoisy-out\n0\n` | test | 0.094 | 通过 |
| `…::shell_query_is_served_by_the_hosts_query_path` | 覆写 `query` 的宿主：查询走 `query`，`system` 走 `run` | test | 0.164 | 通过 |
| `…::a_deep_member_chain_compiles_on_a_small_caller_stack` | 在 1 MiB 栈的线程上经桥运行 `rows[0].a.b.c`：编译并运行成功，输出 `deep` | test | 0.156 | 通过 |
| `…::a_source_error_is_reported_before_anything_runs` | 源错误以自己的阶段报告，宿主零调用 | test | 0.177 | 通过 |
| `ace-core` 单元 `source::shell_ops::tests::catalog_lists_six_fixed_symbols` | 目录恰有六个内建 | test | 0.019 | 通过 |
| `…::bare_names_are_exactly_the_catalog` | 裸名判定与目录一一对应 | test | 0.015 | 通过 |
| `…::overload_selection_admits_both_text_values` | 两种文本值类型都选得到重载 | test | 0.031 | 通过 |
| `ace-core` 单元 `source::packages::binding::tests::shell_host_bare_calls_in_a_package_body_follow_the_capability` | 包面：能力位关闭时未定义的 `exit`、`system` 仍是绑定层的 `source.module-symbol`；打开时透传 | test | 0.074 | 通过 |

最长 0.764s。日常用例不调 rustc：这些用例只走进程内的编译器前端、降级器与执行器。

**V 与 AC 的证据对应**：V-01 → 四条 `v01_*` 加绑定层用例；V-02 → `v02_*` 与桥的 `v11_*`；V-03 → `v03_*`；V-04 → 车道与桥的 `v04_*`；V-05 → 车道两条 `v05_*` 与单元的预算用例；V-06 → 车道 `v06_*` 与释放二进制；V-07 → 车道与桥的 `v07_*`；V-08 → 两处 `v08_*`；V-09 → 桥的 `v09_*` 与 av-core 的重入守卫用例；V-10 → 车道两条 `v10_*` 与桥的 `v10_*`；V-11、V-12 → 车道 `v11_*`、`v12_*`；V-13 → 上面的固定组与基线对照；V-14 → 仓外消费者；V-15 → 车道 `shell_run_writes_its_streams…` 与桥 `shell_run_output_reaches…`；V-16 → 桥 `a_console_script_without_the_console_lane…`；V-17 → 桥 `unsupported_request_inputs…`；V-18 → av-core 的重入守卫与 panic 两条单元；V-19 → 桥 `a_deep_member_chain…`；V-20 → av-core 单元两条 `query` 用例与桥 `shell_query_is_served…`。AC-03 由 V-04、V-05 兑现，AC-04 由 V-06、V-07，AC-05 由 V-08～V-10 与 V-15～V-19。

### T-05 记录（第三轮，第二次返修后，2026-11-28，工作树 `plan-1150-dev` @ `17f6254f9`）

返修提交：`2c4c98bd8`（`ShellHost` 增加 `last_status` 与具名的默认入口 `query_from_run`，前端线程失败归 `HostFailure`）、`17f6254f9`（规范 SD-01）。以下都是这个提交上的事实；第二轮记录里的基线收据、29 条基线既有红的清单与归类继续有效，这里不重复。

**固定组**。命令同前。占用检查：启动时另一会话在跑 `ace-av` 的 nextest，等到机器空闲（17:10:07）才启动，空闲内存 11.9 GB。

| 测试模块/实际范围 | 结果与执行/排除数 | 准备/构建 | 发现 | 测试 | 清理 | 总墙钟 |
|---|---|---|---|---|---|---|
| `ace-lowering` | 通过：执行 9，排除 0 | 五组合计 235s，未按组拆分 | 未单独计时 | nextest 0.08s（进程 1.7s） | 驱动无单独清理阶段 | 计入驱动总计 220s |
| `ace-facade` | 退出码 100：执行 114，通过 113，红 1（基线既有） | 同上 | 未单独计时 | nextest 3.4s（进程 38.4s） | 同上 | 同上 |
| `ace-av` | 退出码 100：执行 1892，通过 1877，红 15（基线既有），跳过 33 | 同上 | 未单独计时 | nextest 52.8s（进程 59.1s） | 同上 | 同上 |
| `ace-source` | 退出码 100：执行 1151，通过 1149，红 2（基线既有），跳过 1 | 同上 | 未单独计时 | nextest 9.6s（进程 12.1s） | 同上 | 同上 |
| `ace-host` | 退出码 100：执行 145，通过 133，红 12（基线既有），跳过 41 | 同上 | 未单独计时 | nextest 56.4s（进程 58.4s） | 同上 | 同上 |

清单 `3c8ef8b227030b3f`；收据 `plan-artifacts/plan-1150/t05-groups-17f6254f9/results.json`，sha256 前 16 位 `83347750fa8276b3`。

**基线对照**。与第一轮的基线收据逐原子比对：四个对照组里 HEAD 红而基线绿的为 0 条；只在 HEAD 出现的原子共 56 条，其中 47 条是本计划的用例（全绿），9 条属于没有基线对照的 `ace-lowering` 组。红仍是第二轮那 30 条，形状相同。

**V-14 仓外消费者**。`src/main.rs` 的 `query` 覆写改以 `query_from_run` 回退（原来那条 `ShellHost::query(self, cmd)` 会无限递归），并加一条走回退路径的腿（sha256 前 16 位 `97653f8f36a057f0`）。在 `17f6254f9` 上运行退出 0，0.19s，三腿输出：

```text
p1150 pilot PASS outcome=Success { value: Unit, steps: 241 } stdout="a.txt:b.txt\nmarker\n" stderr_empty=true
p1150 deny PASS outcome=Diagnostic { stage: "run", code: "av.error", message: "shell.denied: policy: `echo marker` is not allowed here", span: Some(AceSpan { start: 96, end: 117 }) } stdout="a.txt:b.txt\n"
p1150 fallback PASS outcome=Success { value: Unit, steps: 89 } stdout="b.txt!\n0\n"
```

日志 `t06-consumer-17f6254f9.log`，sha256 前 16 位 `939b9e02bcdd2c8b`。写这条腿时出过两处错，都是消费者自己的：脚本里的转义引号多了一层，以及给进程传了相对路径的临时目录（进入该目录后相对路径失效）；改用原始字符串与绝对路径。

**返修期间的定向重放**：av-core 单元 9、桥 14、车道 19、释放二进制 1、前端单元 4，全部通过；改过的三个文件 `rustfmt --check` 零差异。

**新增用例 47 条**：第二轮记录里的 44 条不变，这次加三条。

| 新用例 | 行为与判据 | 配置 | 实际秒数 | 结果/≤10s 门 |
|---|---|---|---|---|
| `ace-av-core` 单元 `shell_host::tests::the_default_query_keeps_the_last_status_true` | 默认 `query` 经 provider 自己的 `run` 执行命令，其后 `system_status()` 得那条命令的退出码 3 | test | 0.024 | 通过 |
| `auto-lang-ace-host::p1150_shell_bridge system_status_after_a_default_query_reports_that_commands_exit_code` | 只实现 `run` 的宿主：默认 `shell_query("jfail")` 之后 `system_status()` 得 3，与 `shell_run("fail")` 之后的 3 一致 | test | 0.164 | 通过 |
| `…::a_query_override_falls_back_to_the_captured_stdout_by_name` | 覆写 `query` 的宿主对不在结构化路径上的命令以 `query_from_run` 回退：恰一次 `run`，不递归，退出码可读 | test | 0.158 | 通过 |

这轮收据里最长的一条是 0.451s（释放二进制）。V-21 对应前两条，V-22 对应第三条与消费者的回退腿；其余对应关系同第二轮记录。

## 9. 复审记录

- 2026-11-28，`stage: new | plan_id: PLAN-1150 | plan_revision: 1 | outcome: pass | next: work/T-01`。依据 [Design 62](../../design/62-ace-host-callback-lane.md) r1 与 auto-shell PLAN-084 的缺口表起草：平台操作族加纯 Auto 包装，动态记录与会话文本留作后续阶段。
- 2026-11-28，`stage: work | plan_id: PLAN-1150 | plan_revision: 1 | outcome: needs_replan | worktree_path: D:/autostack/.wt/lang-1150/auto-lang | branch: plan-1150-dev | base_commit: 65e3fbd90 | code_commit: 65e3fbd90（零改动） | task_ids: T-01 完成 | evidence: §4 的 T-01 记录 | next: new`。T-01 推翻了第 1 版的三处前提：`fail` 在 sys 车道不存在；sys 包装带出传递的能力位要求；动态记录的访问写法在前端已支持。工作树零改动。
- 2026-11-28，`stage: new | plan_id: PLAN-1150 | plan_revision: 2 | outcome: pass | next: work/T-02`。机制改为返回真实值的宿主内建目录，仿 `widget.host/1`；动态记录随 `shell_query` 一并交付。目标、对 auto-shell PLAN-084 的承接与「不改指令形状」的约束不变，属于同一目标下的设计修订，沿原授权继续。§4 留下一个未决项，由 T-03 的首个动作回答。
- 2026-11-28，`stage: work | plan_id: PLAN-1150 | plan_revision: 2 | outcome: execution_done | worktree_path: D:/autostack/.wt/lang-1150/auto-lang | branch: plan-1150-dev | base_commit: 65e3fbd90 | code_commit: 402d56d4b（测试证据绑定 0cd4f1dbc，其后一条提交只改规范） | task_ids: T-01～T-05 完成 | evidence: §8 的 T-05 记录 | next: review`。固定组五组相对基面零回归，新增 30 条用例全绿；四个组各有基线既有的红灯（准备缺失 21、主线上过期的基线 8），逐条形状在记录里，不在本计划修。
- 2026-11-28，`stage: review | review_scope: final | reviewer_identity: 为本次终审单独启动的独立子代理上下文，未参与实现；环境披露的模型标识为 GLM-5.4，无会话 ID 可核/limitations: 未重跑完整固定组与 cargo t all（复用 0cd4f1dbc 冻结收据）；包面只做绑定层核对；栈溢出未定位到具体函数，基面其他 Dyn 车道是否同样溢出未验证；每用例耗时取自 nextest（稳定版 rustc 无 --report-time）；仅 Windows x64 | plan_id: PLAN-1150 | plan_revision: 2 | outcome: needs_fix | worktree_path: D:/autostack/.wt/lang-1150/auto-lang | branch: plan-1150-dev | reviewed_commit: 402d56d4b784c9ef3cb7f75c1a11e77b00f73a2e | base_commit: 65e3fbd902c45076f1548a0661c2bb15880f3b75 | dependency_revisions: 测试证据绑定 0cd4f1dbc6cbe19fed4695969e7eafd1f4db6c0b（至评审提交仅 1 行规范差异，代码树相同）；master 4214cbebb94ccf5d1ac6b212e8670ba91d0817a4 相对基面只多计划与设计文档提交；rustc 1.98.0 / cargo 1.98.0 / cargo-nextest 0.9.138 | spec_inputs: docs/specs/ace-migration/m2-host.md sha256 9fa445321c904bbfd421c686d431ca48a5d000d5512f3ce7233f2e487bbc452c；docs/specs/ace-migration/m2-os-apps.md sha256 7aeb53bfd805f4116a2091b470de6056378421fe8210c4d61186550310719c0d；计划文件 sha256 16cef9c9fa0c1c4dc92f0526e307af56b5d9d0f97a5b22364996319e62739614 | acceptance_results: AC-01 pass；AC-02 pass；AC-03 partial（记录节点/深度超限为 Error 而非 Resource，R-03）；AC-04 partial（取消子句通过，arena 归属声明与 V-06 判据不成立，R-02）；AC-05 partial（签名、同跑、重入、导出退出通过；shell_run 输出去向与 §5.4 不符 R-01，拒绝在派发之后 R-04，grants/provider 静默忽略 R-05）；V-01～V-05、V-07～V-12、V-14 pass；V-06 partial；V-13 pass（按相对基线零变化口径，29 条基线既有红具名保留）；AC-06 本次评审完成；AC-07 pending(merge) | pending_closeout_gates: 修复后在新冻结提交上重放受影响的 V-04～V-08、V-10 与新增用例，并重跑受影响固定组并集（ace-av、ace-facade、ace-source；改 lowering/av-core 则加 ace-lowering、ace-host）；29 条基线既有红保持具名、不计 PASS；AC-07（规范落盘、合入、wt-guard、向 auto-shell PLAN-084 交接）由 merge 承担 | findings: R-01 blocking；R-02 blocking；R-03 blocking；R-04 should-fix；R-05 should-fix；R-06 should-fix；R-07 should-fix；R-08～R-12 note | evidence: D:/autostack/plan-artifacts/plan-1150/review/review-report.md（sha256 0abcbcc7fb494dbeae64d38dcf791f008ad6b7e8b84693a5971f229ca0189560）及其探针输出、nextest 计时、两套固定组收据 | next: work（计划回到 executing，重开 T-02、T-04、T-05 及其证据；按 R-01～R-07 修复并提交，在新提交上做受影响条目的定向复审）`。
  - 复审者独立成立的部分：`mir.rs`、`abc.rs`、`contract.rs`、`abc_verify.rs` 与基面逐字节相同；两套收据逐原子比对，HEAD 红而基线绿的为 0，29 条红的 panic 文本两边相同；30 条新用例最长 0.179s，无可达的构建子进程；它自选的 27 个反例里，能力位门（两个面、六个名字）、同名优先、拒绝后不再调用、取消、两处重入、1 MiB 边界、非法 UTF-8、import 准入、`exit` 映射、panic 后的状态、线程隔离全部符合预期。
  - 发现摘要：R-01 `shell_run` 的 stdout/stderr 校验后被丢弃，§5.4 要求写进 console 捕获；R-02 记录是脱离 arena 账本的 Rust 自有值（只做 `shell_query` 的脚本 arena 分配为 0），「由 arena 拥有」不成立，V-06 的「确有分配」来自脚本自己的字符串拼接；R-03 记录超过 json 节点或深度预算时被改写成 `Error`，不是 `Resource`；R-04 `console=false` 的拒绝发生在宿主回调之后；R-05 `grants`、`provider` 被静默忽略；R-06 `attach_borrowed`/`attach` 的作用域在非 LIFO 释放或 `mem::forget` 下留悬垂指针（安全代码里复现 use-after-free），共享形跨线程释放会泄漏挂载；R-07 三层以上成员读链的拼接在 1 MiB 主线程上编译期栈溢出、进程中止；R-08～R-12 是条文、规范精度与范围外的备注。
- 2026-11-28，`stage: work | plan_id: PLAN-1150 | plan_revision: 2 | outcome: execution_done | worktree_path: D:/autostack/.wt/lang-1150/auto-lang | branch: plan-1150-dev | base_commit: 65e3fbd90 | code_commit: d34f0a940 | task_ids: T-02、T-04、T-05 返修后重新完成 | evidence: §8 的 T-05 第二轮记录 | next: review`。返修提交 `64675e53e`、`3421816c1`、`94464f86f`、`d34f0a940` 关闭 R-01～R-07：`shell_run` 的流经 console 宿主写进捕获；记录超预算原样是 `Resource`；挂载改成闭包式，不再暴露作用域对象；console、`grants`、`provider` 的拒绝都在任何宿主回调之前；前端在 VM 栈的线程上编译。计划条文按 R-02、R-08、R-10 订正（§5.1～5.5、§6 的 V-05、V-06、V-14 与新增的 V-15～V-20、§7 的 AC-03～05），规范 SD-01 的资源、挂载、上限、公开桥各行与边界列表按实测重写，Design 62 的两个跨仓链接改对层级。新冻结提交上五个固定组相对基面零回归，44 条新用例全绿。备注项里没有改的：固定组准备阶段为 `ace-av` 用 `--release` 构建三个工具，是仓库既有配方，留给仓库所有者。
- 2026-11-28，`stage: review | review_scope: final | reviewer_identity: 第一轮终审的同一个独立子代理上下文，未参与实现与返修；环境披露的模型标识为 GLM-5.4，无会话 ID 可核/limitations: 未重跑完整固定组与 cargo t all（复用 d34f0a940 冻结收据）；包面仍只做绑定层核对；深成员链只量了阈值、未定位到具体函数；44 条用例的逐用例会话计时与编译器警告检查 NOT_RUN（机器被其他会话占用，按协调者指示不再等待）；仅 Windows x64 | plan_id: PLAN-1150 | plan_revision: 2（评审开始时的现行版本；评审进行中的 16:46:49，master 上的计划改为第 3 版、status executing，提交 6645ac7f4，d34f0a940 未实现第 3 版的 last_status、query_from_run、V-21、V-22） | outcome: needs_fix | worktree_path: D:/autostack/.wt/lang-1150/auto-lang | branch: plan-1150-dev | reviewed_commit: d34f0a9404b899fc658a12195934527e75cf6108 | base_commit: 65e3fbd902c45076f1548a0661c2bb15880f3b75 | dependency_revisions: 返修差异 402d56d4b..d34f0a940（4 个提交）；固定组证据绑定 d34f0a940（清单 72b1c1458c02c8eb）；master 6645ac7f4c91008b505318eb172b10b7d266200e 相对基面只多计划与设计文档提交；rustc 1.98.0 / cargo 1.98.0 / cargo-nextest 0.9.138 | spec_inputs: docs/specs/ace-migration/m2-host.md sha256 84ed8470877f47470f402bf41ab1f231151bf3d0fe37a473d265b67b901df657；docs/specs/ace-migration/m2-os-apps.md sha256 7aeb53bfd805f4116a2091b470de6056378421fe8210c4d61186550310719c0d；计划文件 sha256 评审开始时 ba1e1fa18d2c49d72209bc59d2821dbb61333542e425ec350abc47a4731fcd1f（第 2 版），结束时 fd7833e285bacd1f1ad2c1efd66336cb8b67bef8336e9bdec3eddfabe07c83dc（第 3 版） | acceptance_results: 第一轮 R-01～R-06 关闭，R-07 现实范围内关闭（残余 R-15）；AC-01～AC-05 pass；V-01～V-20 pass（按各自写明的预期；V-14 的 query 回退分支未被脚本执行，R-13）；第 3 版新增的 V-21、V-22 在 d34f0a940 上未实现；AC-06 本次评审完成；AC-07 pending(merge) | pending_closeout_gates: R-13、R-14 返修并提交后，在新提交上重放 V-10、V-14、V-20 与 V-21、V-22 以及车道、桥的受影响用例，重跑受影响固定组并集（ace-av、ace-facade；改 av-core 或前端时加 ace-source、ace-host），并同步 SD-01 的 ShellHost 方法数与 system_status 语义；30 条基线既有红保持具名、不计 PASS；AC-07 由 merge 承担 | findings: R-01～R-06 closed；R-07 closed（残余见 R-15）；R-14 blocking；R-13 should-fix；R-15～R-21 note | evidence: D:/autostack/plan-artifacts/plan-1150/review/review-report-2.md（sha256 125874049b7904f5b3056fd8b7dd59fc44f9e4b1312389e07c0027616323e10d）及同目录的探针输出与两套固定组收据 | next: work（计划已在第 3 版下回到 executing，T-04、T-05 已重开；按 R-13、R-14 修复并提交，在新提交上做受影响条目的定向复审。这是第二次终审未通过，下一次交接前请先核对返修的覆盖调整：V-21、V-22 与带回退的拆分宿主用例）`。
  - 第二轮复审成立的部分：R-01～R-06 逐条关闭，R-07 在现实范围内关闭（从 1 MiB 线程经桥，深度 90 以内可编译）；AC-01～05 与 V-01～V-20 按写明的预期全部通过；`mir.rs`、`abc.rs`、`contract.rs`、`abc_verify.rs`、`instr_spec.rs`、`ownership.rs` 与基面相同；它自己的逐原子比对同样是 HEAD 红而基线绿为 0；44 条新用例全过。新发现两条都出在返修新加的 `query` 默认方法上：R-14（阻断）——默认路径直接调宿主的 `run`，绕过了桥记退出码的地方，默认 `shell_query` 之后 `system_status()` 读到旧值，与 §5.1 相悖；R-13（应修）——默认实现没法从覆写里调用，`ShellHost::query(self, cmd)` 解析回覆写本身，无限递归直至进程中止，仓外消费者恰好带着这条没被试点脚本走到的分支。备注七条：约 95 级以上的成员链仍会中止（R-15）、第二轮记录把第 30 条红写错了名字且 AC-06 仍写 V-01～V-14（R-16）、前端线程失败被报成 `Denied`（R-17）、缺省预算下指令步数先于 1 MiB 上限耗尽（R-18）、脱离账本的文本运行期没有总量上限（R-19）、条文在 `plan_revision: 2` 下变动（R-20）、借用挂载遮蔽嵌套共享挂载只写在代码注释里（R-21）。
- 2026-11-28，`stage: new | plan_id: PLAN-1150 | plan_revision: 3 | outcome: pass | next: work/T-04`。语义修订：第 2 版到第 3 版改了 §5.1～§5.5 的设计条文、§6 的用例表与 §7 的 AC-03～05 文字，并给公开 trait 加了方法。逐项都是两轮独立终审的更正意见，目标、验收的 ID 与阈值没有放宽：AC-04 从一句不成立的机制陈述改成可验证的同一意图（宿主值不泄漏），另加活槽位预算一条；AC-03、AC-05 是加严；`query`、`query_from_run` 与 `last_status` 是为 auto-shell PLAN-084 的 T-02 补的接口（同一条命令 `system` 要纯文本、`shell_query` 要记录），在 auto-shell 计划 §4 记录的授权之内（用户 2026-11-28 选定「补 auto-lang 接口，保持 PLAN-084 的验收不变」，并授权本会话在 auto-lang 另起计划实施）。返修提交 `64675e53e`、`3421816c1`、`94464f86f`、`d34f0a940` 在第 2 版下完成，证据保留；第 3 版余下的只有 R-13、R-14 与备注项的返修，落在 T-04、T-05。
- 2026-11-28，`stage: work | plan_id: PLAN-1150 | plan_revision: 3 | outcome: execution_done | worktree_path: D:/autostack/.wt/lang-1150/auto-lang | branch: plan-1150-dev | base_commit: 65e3fbd90 | code_commit: 17f6254f9 | task_ids: T-02、T-04、T-05 第二次返修后重新完成 | evidence: §8 的 T-04 第二轮返修记录与 T-05 第三轮记录 | next: review`。返修提交 `2c4c98bd8` 与 `17f6254f9` 关闭 R-13、R-14 与备注 R-17，并按 R-15、R-18、R-19、R-21 订正规范；R-16 的两处文字已在本文件改正。交接前按复审的要求核对了返修的覆盖：R-14 与 R-13 各有桥与 av-core 两层的直接用例（V-21、V-22），消费者的回退腿走到原先递归的那条分支；新冻结提交上五个固定组相对基面零回归，47 条新用例全绿。
- 2026-11-28，`stage: review | review_scope: final | reviewer_identity: 前两轮终审的同一个独立子代理上下文，未参与实现与返修；环境披露的模型标识为 GLM-5.4，无会话 ID 可核/limitations: 未重跑完整固定组与 cargo t all（复用 17f6254f9 冻结收据）；包面仍只做绑定层核对；R-17 只按代码核对；深成员链本轮未重跑；合并后的树上未跑任何一组；一次 git merge-tree --write-tree 试合并（评审中，没有隔离对象写入）很可能向共享对象库写过对象，事后核对这些对象已不在库中，ref、索引、工作文件未改动；报告第一次写错了路径（D:\autack，仓库之外），已删除；仅 Windows x64 | plan_id: PLAN-1150 | plan_revision: 3 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1150/auto-lang | branch: plan-1150-dev | reviewed_commit: 17f6254f9208436d16f97b56a4170f2aca224a28 | base_commit: 65e3fbd902c45076f1548a0661c2bb15880f3b75 | dependency_revisions: 第二次返修差异 d34f0a940..17f6254f9（2 个提交）；固定组证据绑定 17f6254f9（清单 3c8ef8b227030b3f）；master 在评审期间从 5c76c7719 走到 bb3880e5f39bea90cdc7b1f574f8d398d1663268，相对基面多出 PLAN-1151 的 4 个与 PLAN-1135 的 9 个代码文件，其中只有 core/src/source/packages/binding.rs 与本计划同文件（两边的改动不相邻）；对 ec42dc5a8 的试合并不冲突（对象写入已隔离）；分支已在评审后变基到 ec42dc5a8 之上（17f6254f9 对应 a102a57c3bf007264298e9beb7f9bc131，15 个补丁逐一相同），另有 3cbeacc9d、3cd148e97 两个只改链接目标的提交，分支顶端 3cd148e9778205e18300917d2d799d2778a433dc；rustc 1.98.0 / cargo 1.98.0 / cargo-nextest 0.9.138 | spec_inputs: docs/specs/ace-migration/m2-host.md sha256 91af10fb2254cdca92d3eae2de1cde32aa4bf278fbc682ecaed15b4b6c662be5；docs/specs/ace-migration/m2-os-apps.md sha256 7aeb53bfd805f4116a2091b470de6056378421fe8210c4d61186550310719c0d（两者是评审提交上的版本；分支顶端因改链接各差一行，为 2470c555d3c70bf6caf640302823bd5d691d049301a875badd7b1b23a998e7aa 与 56ac518327e2080c1df3b70e1d7a9c954622fcf184542d712b2afb5172a87fa4）；计划文件 sha256 37301cd7118bcd2a7bc5a4142eecf8be8d489db00598f39b21b88af2250ccbbf（第 3 版） | acceptance_results: AC-01～AC-05 pass；V-01～V-22 pass（V-13 按相对基线零变化口径，30 条基线既有红具名保留）；R-13、R-14 closed；R-17 closed（按代码）；R-15、R-18、R-19、R-21 已写进 SD-01；R-16、R-20 已订正；AC-06 本次评审完成；AC-07 pending(merge) | pending_closeout_gates: 合入后在合并结果（master 含 PLAN-1151 与 PLAN-1135）上重跑 ace-source、ace-av、ace-facade，出现相对基面的新红则回到工作；30 条基线既有红保持具名、不计 PASS；两条既有性质（脱离账本的文本运行期无总量上限、前端成员链递归约 90 级）按计划 §10 路由给各自属主；AC-07（规范落盘、合入、wt-guard、向 auto-shell PLAN-084 交付提交号与接口说明，说明里写明覆写 query 时用 self.query_from_run(cmd) 回退、last_status 由宿主报告）由 merge 承担 | findings: R-13 closed；R-14 closed；R-17 closed（按代码）；R-22～R-27 note；无阻塞项、无应修项 | evidence: D:/autostack/plan-artifacts/plan-1150/review/review-report-3.md；同目录 probe-main-r3.out.txt sha256 4555e28592d7d5b87a576ff9b50890fae6fe10ff62eb82a6b663409e0698a548；probe-r3-fallback-demo.out.txt sha256 370e87c8519031b701fd8c126c62a0f549d152d694f643debf68a3d86fcd0615；probe-r3-fallback-demo-old.out.txt sha256 f794ddce64a5eb9d698389a150e568f9f917b22dad91fa376a6eb150812bb591；r3-consumer-replay.out.txt sha256 13bf483db60f395e42792260e1a6da35fcf00f5f9a463a2989c984362405e2e1；analyze_receipts_17f6254f9.out.txt sha256 677b4764af7f693f36162e0a3bac2c2be7e211eff70ebc18275b7c3f6a100ba9；timings-session-r3.txt sha256 209c2ae253d7a3df9435eca26ed97e425a13913893bd50cd2b4589a0b5431b3b；执行者收据 t05-groups-17f6254f9/results.json sha256 83347750fa8276b3826ef6cd88315f8ce67e61ee071697c050d69e3b73e6475b、t06-consumer-17f6254f9.log sha256 939b9e02bcdd2c8b58e7efca12e3c811f9d2114271c04b1cbf9ed0630c6d3888、t05-groups-base/results.json sha256 f1b63ccc75fb7a60eac47e8a0a6520ad3eb16efd26ee6b307af1eabffaefe692 | next: merge（按 AGENTS.md §5；合入后先完成上面的合并结果重跑，再归档）`。收据逐字取自复审报告的最终稿（复审者在 20:53 的初稿之后又定稿一次，结论不变，`limitations`、`dependency_revisions`、`spec_inputs`、`pending_closeout_gates` 四栏更新为主线合入 PLAN-1135 与本分支变基后的事实），报告 sha256 `43cebe23ad9e8c935c9fa30084cfa3fb4ee1da7df2c271027d9d0cfef661dbe1`。
  - 第三轮复审成立的部分：R-13 与 R-14 各有复审者自选输入的运行证据（默认 `query` 执行了退出码为 3 的命令之后 `system_status()` 得 3；消费者形态的回退演示 `Success`，而旧写法的演示进程中止，与规范所述一致）；第一轮的 R-01～R-07 保持关闭；AC-01～05 与 V-01～V-22 全部通过，47 条新用例它全部重放；第 3 版条文与 SD-01 描述代码现在的行为，没有削弱任何已约定的要求；本计划自己的文件里零编译器警告。备注六条：R-22 主线在评审期间合入了 PLAN-1151 的代码，与本计划无文件重叠、试合并不冲突，但合并后的树上没有跑过任何一组（主干后来又合入了 PLAN-1135，与本计划同文件 `binding.rs` 的只有它的一处，两边改动不相邻）——合入后先在合并结果上重跑 `ace-source`、`ace-av`、`ace-facade` 再归档；R-23 旧的回退写法（在覆写里调用 `ShellHost::query(self, cmd)`）仍会中止进程，只有文档拦着，交接时放在显眼处；R-24 `last_status` 是必需方法，退出码的正确性全在宿主；R-25 本节第二轮收据的 `evidence` 一栏被我压缩过，逐个文件的哈希在复审报告原文；30 条基线既有红里 7 条 `plan1094_py_*` 的文本只差 `wall_ms` 数值、1 条是同一断言下移了 61 行，其余逐字相同；R-26 编译器警告的分布；R-27 Design 62 把公开入口的路径少写了模块，实际是 `auto_lang_ace_host::shell_bridge::run_shell_script`。
- 2026-11-28，`stage: merge | PLAN-1150:r3 | checkpoints: prepared, landed, canonical_verified | plan_revision: 3 | reviewed_commit: 17f6254f9208436d16f97b56a4170f2aca224a28 | delivery_commit: f217fe68e（主线尖端，等于计划分支尖端） | landing: ff-only，没有合并提交 | canonical: docs/specs/ace-migration/m2-host.md sha256 2470c555d3c70bf6caf640302823bd5d691d049301a875badd7b1b23a998e7aa；docs/specs/ace-migration/m2-os-apps.md sha256 56ac518327e2080c1df3b70e1d7a9c954622fcf184542d712b2afb5172a87fa4 | next: archive`。
  - `prepared`：评审提交之上只有两个改规范链接目标的提交（指向归档路径）。主线在评审期间持续前进，分支一共变基三次，每次 `git range-diff` 都是 15 个评审提交逐一相同、没有冲突；两次变基之间主线新增的只有别的计划的提交与文档。
  - 合并结果上的门禁（复审 R-22）：第一次变基后的尖端 `3cd148e97`（主线 `ec42dc5a8`，含 PLAN-1151 与 PLAN-1135，加本计划）上，从 20:56 起等机器空闲，21:24:40 开跑五个固定组，准备 657s（主线的新改动让 ace-core 及依赖重编），运行 226s；清单 `0e858e96be16a6ec`，收据 `t05-groups-3cd148e97/results.json` sha256 前 16 位 `6fec0c8a65a06705`。逐原子对照基线：HEAD 红而基线绿的为 0。`ace-lowering` 9/9（0.1s）；`ace-facade` 114 条，113 过、1 红（4.1s）；`ace-av` 1892 条，1877 过、15 红、33 跳过（62.8s）；`ace-source` 1163 条，1161 过、2 红、1 跳过（10.8s），其中 PLAN-1135 与 PLAN-1151 新增的 12 条也全绿；`ace-host` 145 条，133 过、12 红、41 跳过（52.5s）。本计划 47 条新用例全绿，最长 0.713s。红仍是基线既有的那批。
  - 其后主线又合入了 PLAN-1152 的三个代码文件（新用例文件、`av/tests/conformance.rs` 的注册行、`verify.rs`）。第二次变基后的尖端 `62f709df4` 上做定向重放（等机器空闲后）：车道 19（0.20s）、PLAN-1152 的 7 条（0.11s，与本计划的注册行同在一个二进制里）、释放 1、av-core 单元 9、前端单元 4、桥 14，全部通过；三次重编分别 25s、20s、48s。再往后主线只多了一个文档提交，第三次变基后的尖端 `f217fe68e` 与重放过的 `62f709df4` 只差两个文档文件的 4 行，代码树相同。
  - `landed`：主检出上 `git merge --ff-only plan-1150-dev`。第一次尝试被拒——恰在重放之后主线又多了一个文档提交；按规程没有改成普通合并，重新变基后再快进。落地的尖端与分支尖端相同，基面是它的祖先。
  - `canonical_verified`：两份规范在主线上的哈希如上，与评审提交各差一行链接；收据里 30 条基线既有红保持具名，不计通过。
- 2026-11-28，`stage: merge | PLAN-1150:r3 | checkpoints: archived, cleaned | completion_kind: delivered | delivery_commit: f217fe68e | archive: docs/plans/archive/1150-ace-host-shell-callback-lane.md | archive_commit: 8fb2ca0d2 | cleaned: 两个工作树经 wt-guard 报 clean 后移除，分支与组目录已删，证据范围已删，登记表已刷新`。
  - `archived`：`git mv` 进 `docs/plans/archive/`，`status: archived`，七个任务全部勾选；本文件里指向 Design 62 的相对链接、Design 62 与两份规范里指向本文件的链接都改到归档路径，逐一从主检出核对解析得到；Design 62 另按复审 R-27 把公开入口补成带模块的完整路径，并补上 `last_status` 与 `query_from_run`，阶段表里阶段 1 记为已交付。文档改动与移动一并提交在主线上（`8fb2ca0d2`）；主检出上其他会话的未提交文档没有被带入。
  - `cleaned`：移除前再次确认分支尖端在主线的祖先链上、两个工作树都没有未提交改动，`wt-guard.ps1` 对 `D:/autostack/.wt/lang-1150/auto-lang` 与同组的 `auto-down` 都报 clean。随后 `git worktree remove` 两处、`git branch -d plan-1150-dev`（原尖端 `f217fe68e`）、删除空的组目录；构建产物随工作树一起删除，没有回收到别处。证据范围 `D:/autostack/plan-artifacts/plan-1150/` 整个删除（43,200 个文件，约 12.9 GiB，绝大部分是仓外消费者与复审者探针的构建产物），其中仍需要的数字都已写进本文件；`D:/autostack/plan-artifacts/.retention/policy.json` 记下这次删除，没有需要保留的未决项。没有具名的未解决问题需要持有这个范围：30 条基线既有红与两条既有的性质都是主线上有待归属的事项，在主线上可重新得到。
  - 落地不是部署：本计划只改 auto-lang 的源码与规范，auto-shell 经 path 依赖直接取用，没有需要重建或重启的发布产物。
  - 批量回归到期检查：1150 能被 10 整除，到期。结果记在下一条。
- 2026-11-28，`stage: regress | PLAN-1150 | covered_commit: 607e8cd19 | verdict: known-reds-only`（收据 `docs/plans/.last-batch-regression.json`）。
  - 主检出上 `cargo t all` 跑完一轮：37 组，29 过、5 红、3 不适用，原子项 3016；准备 46s（同一天的第一次冷准备 637s），运行 209s；固定配置 `a560d219…` 与 PLAN-1140 那张收据相同，运行时的 `source_state` 与准备时相同（`d7718ee3…`），清单 `ab5c8fa1…`（`results.json` 的 sha256 前 8 位）。前两次尝试作废，不作证据：第一次准备之后主线上落了 PLAN-1153 的进度提交，运行按规程立即拒绝；第二次跑了 246s，但包装脚本把 infra-fixed 一条用例断言文本里的 `PREPARATION_REQUIRED` 当成了拒绝信号，重试时删掉了它的结果目录。
  - 5 个红组与 PLAN-1140 收据的已知红灯逐条相同（原子身份与失败形状）：`auto-lang` 的 `[WinError 2]`；`auto-lang-core` 的 11 条（`aac_baseline` v01～v06 的身份钉与 `obligation_ledger` 的 5 条 `p985_*`，钉的是 `m2-certification.md`、Design 59、`m2-numbers.md`，这三个文件在窗口 `11a572478..607e8cd19` 的 292 个提交里没有改动）；`auto-generation-core` 的 5 条 `plan988_byte_consumers`；`infra-meter` 的 1 条；`infra-fixed` 的 2 条。没有新红灯；上一张收据里那条 `a2r-std` 的回环抖动这次是绿的。
  - 边界：`all` 是显式的语言组并集，不含 `ace-av`、`ace-facade`、`ace-source`、`ace-host`。§10 所列这四组的 29 条基线既有红不在本批量的覆盖里，它们在合入后的合并结果上的情况见上面 `prepared` 检查点的逐原子对照。

## 10. 待澄清事项

- 文本上限沿 `json.value/1` 的 1 MiB。auto-shell 的真实脚本若需要更大的 `system()` 输出，要提高上限或改成分块；实施按 1 MiB 进行，由用户确认是否调整。
- 普通 Auto 的纯源码入口是否支持 Dyn 的成员读与下标（§4）。**已由 T-03 实测回答：支持**，`rows[0].name` 可用，无需前端改动。
- 会话里的文本状态、会话内回调与执行中取消属 Design 62 的阶段 2，本计划不涉及；auto-shell PLAN-084 的 T-03 等它。
- `ace-facade`、`ace-av`、`ace-source`、`ace-host` 四个固定组在基面 `65e3fbd90` 上合计有 29 条既有红（T-05 记录逐条列了形状）：21 条是冷工作树里的准备缺失，8 条是主线上过期的断言或清单。本计划没有让任何一条由绿变红，也没有修它们；它们需要在主线批量回归时归属到具体的计划。
- 两条既有的性质不在本计划范围内，建议路由给各自的属主：执行器对脱离 arena 账本的文本没有运行期的总量上限（宿主值一次调用至多 1 MiB，但脚本持有的总量只受源码里变量数限制）；前端对嵌套成员链的递归，缺省 16 MiB 的栈约 90 级即溢出。本计划只把它们写进规范的边界。
