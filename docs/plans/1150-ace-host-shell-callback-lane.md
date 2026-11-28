---
plan_id: PLAN-1150
status: executing
feature_name: ACE 宿主 Shell 回调车道（shell.host/1 内建目录与公开桥 run_shell_script）
author: [ZCode]
created_at: 2026-11-28
updated_at: 2026-11-28
plan_revision: 2
current_step: 4
total_steps: 7
depends_on: [PLAN-964, PLAN-117, PLAN-120, PLAN-1124, auto-shell/PLAN-084]
supersedes_spec_components: [docs/specs/ace-migration/m2-host.md, docs/specs/ace-migration/m2-os-apps.md]
new_spec_components: []
touched_goals: [GOAL-003]
affects: [ace-migration/m2-host]
---

# [PLAN-1150] ACE 宿主 Shell 回调车道（shell.host/1 内建目录与公开桥 run_shell_script）

## 0. 变更摘要

[Design 62](../design/62-ace-host-callback-lane.md) 的首个计划。让嵌入宿主经公开接口向 AV 脚本提供 Shell 回调：新增**返回真实值的宿主内建目录** `shell.host/1`，仿照既有的 `widget.host/1`；`auto-lang-ace-host` 新增入口 `run_shell_script`，签名里不出现 ACE 内部类型。不改 `HostCall` 的指令形状，不新增 MIR/ABC 指令。

交付后，auto-shell PLAN-084 可以在 AV 上按原有写法运行 `system(cmd) -> Str`、`shell_query(cmd) -> 记录列表`、`shell_run(cmd) -> int`、`system_status() -> int`、`export(k, v)`、`exit(code)`，并用 `rows[0].name` 访问记录。宿主拒绝成为一次带诊断文本的运行错误。

**第 2 版修订**（T-01 实测后）：第 1 版设计的是平台操作族加纯 Auto 包装，并预留了「脚本车道动态记录」作为后续阶段。T-01 推翻了这两点的前提，机制改为宿主内建目录，动态记录随 `shell_query` 一并交付。目标与对 auto-shell PLAN-084 的承接不变；详见 §4 的 T-01 记录与 §9。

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

沿 [Design 62](../design/62-ace-host-callback-lane.md) §2 的取舍。链路为：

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
| `system(cmd)` | `auto.shell.system.v1` | `Str` | `StrOwned` | 宿主执行并返回 stdout，去掉末尾换行 |
| `shell_query(cmd)` | `auto.shell.query.v1` | `Str` | `Dyn` | 宿主执行管道，返回记录列表；空结果是空列表 |
| `shell_run(cmd)` | `auto.shell.run.v1` | `Str` | `I32` | 经 Shell 自身的输出路径执行，返回退出码 |
| `system_status()` | `auto.shell.status.v1` | 无 | `I32` | 最近一次宿主执行的退出码 |
| `export(key, value)` | `auto.shell.export.v1` | `Str`、`Str` | `I32` | 导出环境变量，0 为成功 |
| `exit(code)` | `auto.shell.exit.v1` | `I32` | `Unit` | 终止求值，`ExecOutcome::Exit { code }` |

**名字的归属**：这些是裸名，脚本可能自己定义同名函数。规则是用户定义优先——作用域里有同名局部或函数时按普通解析走；能力位未请求时，目录完全不参与解析。

**记录的形态**：宿主以 JSON 文本交回记录，内建用既有的 JSON 解析器把它变成 `Value::List`，每个记录是 `Value::Object`。`[{"name":"a.txt"},{"name":"b.txt"}]` 这样一条 `ls` 管道的结果，脚本就可以 `rows[0].name`。

### 5.2 执行、错误与取消

- 同步执行，全部在调用方线程。宿主 import 的结构准入在 `host::validate`；运行时逐次核对能力位。
- 宿主拒绝或失败：宿主返回错误，执行器得 `HostError::Io(message)`，求值以 `ExecOutcome::Error { message, span }` 终止。该次运行里宿主不再被调用。消息带宿主给的文本，例如 Shell 的安全策略拒绝。
- 命令非零退出不是错误：`system()` 照常返回输出，退出码经 `system_status()` 可读。这与 AutoVM 上 `system()` 的既有语义一致。
- 取消：分派前先查取消标志，标志置位则得 `ExecOutcome::Cancelled`，宿主不被调用。宿主自己持有请求里的同一个标志，在回调内部自行检查；回调返回后的下一条内建调用因这一查而被拦下。
- 重入：宿主回调里再进入执行器，得既有的 `host.reentry` 具名拒绝。

### 5.3 资源上限

- 文本上限每次调用 1 MiB，沿 `json.value/1` 的文本预算；记录的节点数与解析深度上限同样沿用它。超限是 `ExecOutcome::Resource`，不把截断当成功。
- `shell_query` 交回的记录列表由来宾的 arena 拥有，运行结束时 arena 的分配与释放相抵。`system()` 交回的文本是脱离 arena 的自有句柄，由 Rust 所有权在槽位释放时回收，arena 账本不计它。本计划不新建任何宿主侧槽位或账本。

### 5.4 公开桥

```rust
pub struct ShellRun { pub status: i32, pub stdout: Vec<u8>, pub stderr: Vec<u8> }
pub enum ShellHostError { Denied(String), Failed(String) }
pub trait ShellHost: Send {
    fn run(&mut self, cmd: &str) -> Result<ShellRun, ShellHostError>;
    fn export(&mut self, key: &str, value: &str) -> Result<(), ShellHostError>;
}
pub fn run_shell_script(request: &AceRequest, host: &mut dyn ShellHost) -> AceRunReport;
```

`shell_run` 与 `shell_query` 都是 `run` 的不同用法：前者把 stdout、stderr 写进 console 捕获，后者把 stdout 当作记录的 JSON 文本。`request` 沿用既有字段：`console` 决定是否授予打印，`cancel` 是宿主的标志。`AceRequest` 不改。

### 5.5 执行契约

| 字段 | 内容 |
|---|---|
| 规则与边界 | AC-01～05。支持范围是普通 Auto 车道的脚本。排除项见 §1 的非目标；Dyn 上的 `.len()` 与 `for … in` 不在本计划内 |
| 实际路径 | 裸名调用 → `shell.host/1` 目录（resolve 拦截）→ 宿主 import → `PlatformCall` → 执行器分支（重入守卫、能力位、取消）→ `ShellHost` → `Value` 入槽。目录、拦截位置与执行状态的贯通方式是未实测的机制，由 T-02 落实时核对 |
| 所有权与状态 | 宿主交回的值由来宾 arena 拥有。成功：调用、入槽、随帧释放。拒绝：`Error` 终止，其后无宿主调用。取消：`Cancelled`，宿主未被调用。运行结束：arena 分配与释放相抵 |
| 区分性用例 | 合法对照是文本与记录原样往返。错误实现有三类：把拒绝吞成空串；回调后仍派发下一条内建；用户同名定义被内建抢占。见 §6 的 V-04、V-07、V-09 |
| 判据与收口 | 判据是假宿主记录的调用序列、console 捕获的字节、`ExecOutcome` 与 arena 的存活计数。work 阶段填收口证据；review 阶段独立重放 |

### 规范增量

| delta_id | 操作 | 目标 | 当前与交付规则 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-host.md` | 已验接口表新增 `shell.host/1` 目录、`ShellHost` 与 `run_shell_script`；边界节注明 1 MiB 文本上限、同步执行于调用方线程、不改 `HostCall`、Dyn 上无 `.len()` 与 `for … in` | 给嵌入宿主（首先是 auto-shell）一个带文本与记录返回的回调面 | AC-01～05 |
| SD-02 | modify | `docs/specs/ace-migration/m2-os-apps.md` | 984/SHELL 行补本计划的交付与证据指针 | 上游交接可定位 | AC-07 |

## 6. 测试设计

以下均为拟执行，尚未运行。新用例每条须在 10 秒内完成，含准备与清理；日常测试不调 rustc。固定组：`cargo t ace-av`、`cargo t ace-host`、`cargo t ace-facade`，前端有改动时补 `cargo t ace-source`。

| 用例 | AC / 不变量 | 输入或设置 | 入口 | 可观察的预期 | 断言与证据 | 覆盖边界 |
|---|---|---|---|---|---|---|
| V-01 | AC-01，名字归属 | 带 `shell.host/1` 的脚本调用 `system`；另备不带能力位、以及脚本自定义 `fn system` 两个变体 | 普通 Auto 编译入口 | 带能力位的解析为宿主 import；不带的得 `source` 诊断；自定义的按用户函数走 | 编译产物里的宿主 import 符号；两个变体的诊断或调用结果 | 六个内建各一遍 |
| V-02 | AC-02，文本往返 | 脚本 `print(system("echo hi"))`，假宿主返回 `hi\n`、状态 0 | `run_shell_script`，假宿主 | console 为 `hi\n`；`system_status()` 得 0 | console 捕获字节 | ASCII |
| V-03 | AC-02，多字节往返 | 假宿主返回含中文与 emoji 的 UTF-8 | 同上 | console 的字节逐一相等 | 字节比较 | 不含非法 UTF-8 |
| V-04 | AC-03，拒绝不被吞 | 假宿主返回 `Denied("policy: blocked")` | 同上 | `AceOutcome::Diagnostic`，消息含 `policy: blocked`；stdout 为空；假宿主的调用计数停在 1 | 结局与调用序列 | 单次拒绝 |
| V-05 | AC-03，超限 | 假宿主返回 1 MiB 加 1 字节 | 同上 | `ResourceDenied`；console 无截断输出 | 结局 | 仅 stdout 超限 |
| V-06 | AC-04，arena 拥有记录列表 | 脚本做十次 `system` 与一次 `shell_query` 后结束 | 车道执行 | 运行结束 arena 的分配与释放相抵，存活为 0，且记录列表确有分配 | arena 事件 | 被捕获的文本是脱离 arena 的自有句柄，账本不计；不测宿主侧资源 |
| V-07 | AC-04，回调后的取消 | 假宿主在 `run` 内部把请求的取消标志置位，脚本其后还有一次 `system` 与一次 `print` | `run_shell_script`，带标志的请求 | `AceOutcome::Cancelled`；取消后的 `system` 没有到达宿主；`print` 没有输出 | 结局、console 字节数、调用序列 | 标志在回调内置位 |
| V-08 | AC-05，console 与回调同跑 | 脚本先 `print` 再 `system` 再 `print` | 同上 | 两段打印与回调结果都在 console | console 捕获 | 单流 |
| V-09 | AC-05，重入 | 假宿主在 `run` 里再次调用 `run_shell_script` | 同上 | 内层在入口即得 `host.reentry` 的具名拒绝；外层照常结束 | 内层报告 | 单层重入；回调在途时直接触达内建得 `host.reentry` 由车道用例与守卫保证 |
| V-10 | AC-05，导出与退出 | `export("K","V")`；`exit(3)` | 同上 | 假宿主收到键值且得 0；`av.exit`，消息含 3 | 调用记录、结局 | — |
| V-11 | AC-02，记录访问 | 假宿主对 `shell_query` 返回两条记录的 JSON | 同上 | 脚本 `rows[0].name + ":" + rows[1].name` 得 `a.txt:b.txt` | console 捕获 | 两条同形记录 |
| V-12 | AC-02，空查询 | 假宿主返回 `[]` | 同上 | 脚本照常结束，退出 0 | 结局 | 不测缺成员 |
| V-13 | AC-01，既有车道不受影响 | 不带 `shell.host/1` 的既有用例 | `cargo t ace-av`、`ace-source`、`ace-host`、`ace-facade` | 全部照常通过 | 固定组结果 | 既有用例 |
| V-14 | AC-06，仓外消费者 | 仓外 consumer 仅依赖两个公开 crate，跑一条用 `system` 与 `shell_query` 的脚本 | `plan-artifacts/plan-1150/` 下的 consumer | 输出与 V-02、V-11 一致；另加一条宿主拒绝的反例 | consumer 输出 | Windows x64 |

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | 六个内建在带 `shell.host/1` 时解析为宿主 import；不带能力位时不参与解析；脚本自定义的同名函数优先（V-01、V-13） |
| AC-02 | work | `system()` 返回与宿主 stdout 逐字节相同的文本并去掉末尾换行；`shell_query()` 返回的记录可按下标和字段名访问；空查询成功（V-02、V-03、V-11、V-12） |
| AC-03 | work | 宿主拒绝成为带诊断文本的运行错误，该次运行里宿主不再被调用；超限是具名的资源拒绝而非截断成功（V-04、V-05） |
| AC-04 | work | 运行结束 arena 的分配与释放相抵（记录列表由来宾拥有）；回调返回后执行器观察取消标志，后续宿主调用不再派发（V-06、V-07） |
| AC-05 | work | `run_shell_script` 的签名不含 ACE 内部类型；console 与回调可同跑；重入具名拒绝；导出与退出可用（V-08～V-10） |
| AC-06 | review | 独立重放 V-01～V-14，核对 AC-01～05、SD-01、SD-02 与实现一致；未改 `HostCall` 与 MIR/ABC |
| AC-07 | merge | 规范落盘并合入 master；工作树经 wt-guard 清理；auto-shell PLAN-084 收到可定位的交付提交与接口说明 |

## 8. 执行步骤

着手实施时，先在当前工具的 TODO 面板登记这些任务 ID。实施工作树 `D:/autostack/.wt/lang-1150/auto-lang`，分支 `plan-1150-dev`（2026-11-28 已建，基面 master@`65e3fbd90`，组内 auto-down 兄弟为只读依赖）。证据放 `D:/autostack/plan-artifacts/plan-1150/`。

- [x] T-01 核实机制并冻结设计
  - owner_stage: work。核实第 1 版的六条假设，结果与三个改变设计的发现见 §4 的 T-01 记录。原定的「两条有界探针」里的会话文本一项改为读源码：参考会话的变量携带是文本式的，求值前把值作为字面量写进前导，所以只支持 int/bool；会话执行不接 console、后端或授权。这留给 Design 62 的阶段 2。关联 AC-01。
- [x] T-02 建立 shell.host/1 内建目录与执行分派
  - owner_stage: work。依赖 T-01。在前端新增目录与裸名拦截，在降级侧生成宿主 import 声明，在 `av-core` 新增准入与分派模块并接进 `av.rs` 的 `PlatformCall` 分支；用例以假宿主落地。兑现 AC-01、AC-03、AC-04。
  - 2026-11-28 完成。提交 `50b86c1c4`（执行器侧）、`969ff74d3`（前端与降级）、`ac6dc5db7`（17 条永久用例与重入守卫）。宿主对象经线程局部的按次挂载作用域带进执行状态，不改任何运行入口的签名。关闭条件已满足：经普通 Auto 车道运行的脚本调用 `system` 拿到文本；取消与拒绝两条反例在车道层可重放（`cargo test -p ace-av --test conformance plan1150`，17 通过，0.10s）。
  - 实施中的两处更正：适配器给内建生成编号时本族须用全名，否则同模块两个内建撞号；`exit` 的 Unit 结果沿控件内建惯例在 import 签名里记为 `I32`。
- [x] T-03 确认普通 Auto 车道的记录访问
  - owner_stage: work。依赖 T-02。
  - 2026-11-28 完成，答案是**能**：普通 Auto 的纯源码入口里，`shell_query` 返回的 Dyn 可以 `rows[0].name`。试点脚本原文经该车道得 `a.txt:b.txt`，宿主按序收到两次调用，arena 账本闭合（用例 `v11_records_from_shell_query_read_by_index_and_field`）。V-11、V-12 与 V-02、V-03 均已落地。兑现 AC-02。
- [x] T-04 实现公开桥
  - owner_stage: work。依赖 T-03。
  - 2026-11-28 完成。提交 `782337944`：`shell_bridge.rs` 的 `ShellHost`、`ShellRun`、`ShellHostError`、`run_shell_script`；用例 `crates/auto-lang-ace-host/tests/p1150_shell_bridge.rs` 8 条，是仓内永久的嵌入 fixture。`cargo test -p auto-lang-ace-host --test p1150_shell_bridge` 8 通过，0.07s。兑现 AC-03、AC-05。
  - 实施中的更正：av-core 增加 `attach_borrowed`，桥用带借用期的挂载作用域，不需要裸指针或 `Arc`；宿主回调里再起的运行在桥的入口即被 `host.reentry` 拒绝（V-09）。
- [ ] T-05 跑固定组并准备消费者验证
  - owner_stage: work。依赖 T-04。跑 `cargo t ace-av`、`ace-source`、`ace-host`、`ace-facade`，降级器有改动，另加 `ace-lowering`；在证据目录建仓外 consumer 跑 V-13。起草 SD-01、SD-02。兑现 AC-01～05 的最终证据。
  - 进行中：SD-01、SD-02 已起草并提交（`74dc05c37`）。固定组须经准备阶段（`scripts/fixed-tests.py <组> --prepare-only`），冷工作树的准备与运行结果待记。
- [ ] T-06 独立复审
  - owner_stage: review。基于冻结提交重放 V-01～V-14，核对 AC-01～05 与 SD-01、SD-02，并确认没有指令形状的改动。兑现 AC-06。
- [ ] T-07 合入与交接
  - owner_stage: merge。规范落盘，按 `AGENTS.md` §5 合入 master，wt-guard 后清树，向 auto-shell PLAN-084 交付提交号与接口说明。兑现 AC-07。

## 9. 复审记录

- 2026-11-28，`stage: new | plan_id: PLAN-1150 | plan_revision: 1 | outcome: pass | next: work/T-01`。依据 [Design 62](../design/62-ace-host-callback-lane.md) r1 与 auto-shell PLAN-084 的缺口表起草：平台操作族加纯 Auto 包装，动态记录与会话文本留作后续阶段。
- 2026-11-28，`stage: work | plan_id: PLAN-1150 | plan_revision: 1 | outcome: needs_replan | worktree_path: D:/autostack/.wt/lang-1150/auto-lang | branch: plan-1150-dev | base_commit: 65e3fbd90 | code_commit: 65e3fbd90（零改动） | task_ids: T-01 完成 | evidence: §4 的 T-01 记录 | next: new`。T-01 推翻了第 1 版的三处前提：`fail` 在 sys 车道不存在；sys 包装带出传递的能力位要求；动态记录的访问写法在前端已支持。工作树零改动。
- 2026-11-28，`stage: new | plan_id: PLAN-1150 | plan_revision: 2 | outcome: pass | next: work/T-02`。机制改为返回真实值的宿主内建目录，仿 `widget.host/1`；动态记录随 `shell_query` 一并交付。目标、对 auto-shell PLAN-084 的承接与「不改指令形状」的约束不变，属于同一目标下的设计修订，沿原授权继续。§4 留下一个未决项，由 T-03 的首个动作回答。

## 10. 待澄清事项

- 文本上限沿 `json.value/1` 的 1 MiB。auto-shell 的真实脚本若需要更大的 `system()` 输出，要提高上限或改成分块；实施按 1 MiB 进行，由用户确认是否调整。
- 普通 Auto 的纯源码入口是否支持 Dyn 的成员读与下标（§4）。**已由 T-03 实测回答：支持**，`rows[0].name` 可用，无需前端改动。
- 会话里的文本状态、会话内回调与执行中取消属 Design 62 的阶段 2，本计划不涉及；auto-shell PLAN-084 的 T-03 等它。
