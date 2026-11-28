---
plan_id: PLAN-1150
status: executing
feature_name: ACE 宿主 Shell 回调车道（auto.platform.shell 操作族、std::shell 包装与公开桥）
author: [ZCode]
created_at: 2026-11-28
updated_at: 2026-11-28
plan_revision: 1
current_step: 0
total_steps: 7
depends_on: [PLAN-973, PLAN-982, auto-shell/PLAN-084]
supersedes_spec_components: [docs/specs/ace-migration/m2-host.md, docs/specs/ace-migration/m2-os-apps.md]
new_spec_components: []
touched_goals: [GOAL-003]
affects: [ace-migration/m2-host]
---

# [PLAN-1150] ACE 宿主 Shell 回调车道（auto.platform.shell 操作族、std::shell 包装与公开桥）

## 0. 变更摘要

[Design 62](../design/62-ace-host-callback-lane.md) 的阶段 1。让嵌入宿主经公开接口向 AV 脚本提供 Shell 回调：新增平台操作族 `auto.platform.shell.*`，由宿主提供的后端服务；纯 Auto 模块 `std::shell` 把结果拼回脚本值；`auto-lang-ace-host` 新增不暴露 ACE 内部类型的入口 `run_shell_script`。不改 `HostCall` 的指令形状，不新增 MIR/ABC 指令。

交付后，auto-shell PLAN-084 可以在 AV 上运行 `system(cmd) -> Str`、`shell_run`、`shell_query(cmd) -> Str`（JSON 文本）、`system_status`、`export`、`exit`，宿主拒绝成为一次有诊断文本的运行错误。脚本车道的动态记录（`rows[0].name`）与会话文本不属本计划，分别是 Design 62 的阶段 2、3。

## 1. 目标

- 宿主回调能带文本进、带文本出，并与 `print` 在同一次执行里可用。
- 宿主拒绝或失败不被吞掉：求值以具名运行错误终止，诊断带宿主给的文本。
- 回调结果槽位由平台账本拥有：运行结束全部释放，失效句柄具名拒绝。
- 取消沿用请求里的宿主标志，回调返回后的下一条宿主操作不再派发。
- 公开入口的签名里没有 ACE 内部类型，auto-shell 只依赖 `auto-lang-core` 与 `auto-lang-ace-host` 两个公开 crate。

非目标：

- 改 `HostCall` 的指令形状，或任何 MIR/ABC ISA 变更。T-01 的探针若表明非改不可，停止并回到用户做 ISA 评审。
- 脚本车道里的动态记录、会话文本与执行中取消（Design 62 阶段 2、3）。
- 完整旧脚本方言兼容，以及指令步数预算的请求面调整。

## 2. 架构方案

沿 [Design 62](../design/62-ace-host-callback-lane.md) §2 的取舍：Shell 回调走平台操作车道。链路为：

```
脚本 use std.shell.system → std::shell 包装（纯 Auto）
  → auto.platform.shell.* （PlatformCall，授权 platform.shell）
  → 平台账本（结果槽位）→ PlatformIoBackend 的 shell 方法
  → auto-lang-ace-host 的适配后端 → 嵌入宿主 ShellHost
```

`run_shell_script` 沿 `run_sys_script` 的装配与授权纪律：应用模块入口 `app::main`，并入 `std::shell` 及其依赖；只授予 console 能力位、`platform.mem` 与 `platform.shell`。适配后端只服务 shell 族，其余操作转给内部的 Win32 后端，但因为没有授权，脚本调不到它们。

## 3. 技术栈

- `experimental/ace/crates/av-core/src/platform_io.rs`：`PLATFORM_OPS` 目录、`PlatformOpSpec`、`PlatformIoBackend` trait、账本与 `dispatch`。
- `experimental/ace/crates/core/src/source/packages/stdlib.rs`：装配标准库集的登记。
- `stdlib/ace/shell/shell.at`：新增，纯 Auto 包装。
- `crates/auto-lang-ace-host/src/`：新增 `shell_bridge.rs`，公开 trait 与入口。
- 验证入口：`cargo t ace-av`、`cargo t ace-host`、`cargo t ace-facade`（`scripts/test-groups.toml` 的固定组）。

## 4. 需求分析与背景调查

**授权**（2026-11-28）：用户在 auto-shell PLAN-084 的结构化提问中答复——解除方向选「补 auto-lang 接口，保持 PLAN-084 验收」，并授权本会话在 auto-lang 另起计划（经 auto-plan-new 与 ISA 评审），在独立工作树实施并落主线，再回到 PLAN-084。未设预算或自动续行上限。允许的范围是本仓为 PLAN-084 交付宿主回调车道；改写 PLAN-084 的验收不在其内。

**事实来源**：auto-shell PLAN-084 §8.3、§8.4（探针在 auto-lang `91c89c82` 上运行）。此后 `auto-lang-ace-host` 与两份公开契约未改动。

**已在源码中观察到的路径**（auto-lang master，2026-11-28）：

| 事实 | 位置 |
|---|---|
| `PlatformOpSpec` 的形状与 `PLATFORM_OPS` 目录；实参类型可含 `StrView`，两个 `StrView` 的形状 `P_2STR` 已存在 | `platform_io.rs:415-464` 及目录各条 |
| `validate_import`：平台操作的返回类型必须是 `I32`，实参逐个对表，并要求模块声明对应能力位 | `platform_io.rs:1443-1478` |
| `PlatformIoBackend` 的每个方法默认返回「不支持」，各后端只实现自己真正服务的面 | `platform_io.rs:1484` 起 |
| `dispatch(&mut self, backend, spec, args: &[Value], cancel)`：先过 `ProviderScope` 重入守卫与能力位，再按操作分派；`StrView` 实参直接取出字节 | `platform_io.rs:5171` 起 |
| `ProcExit` 由执行器转成 `ExecOutcome::Exit` | `platform_io.rs:5481` |
| sys 包装靠内存区域与字节列表把宿主字节拼回 `Str`，输出上限 64 KiB 每流 | `stdlib/ace/sys/process.at` 的 `spawn_with_output`、`sysplat_win.at` 的 `pf_env_get_opt` |
| `run_sys_script` 的装配与授权，执行时传入 console、授权与后端 | `crates/auto-lang-ace-host/src/lib.rs:561-742` |
| 装配标准库集按文件逐字节登记 | `core/src/source/packages/stdlib.rs:256-270` |

**尚未实测的机制**（T-01 的探针逐条核实）：

- H1：新操作族按 `validate_import` 的 `I32` 返回与对表实参准入，前端解析无需并行的符号表。
- H2：结果槽位可以挂在平台账本上，经向内存区域写出的操作读取，运行结束随账本释放。
- H3：`run_shell_script` 所用的装配 profile 里 `fail(...)` 可用，包装能以消息终止求值。
- H4：console 的打印 import 与 shell 操作在同一模块里通过结构准入。
- H5：适配后端把非 shell 操作转给内部 Win32 后端后，`platform.mem` 仍正常工作。
- H6：`AceRequest` 无需改动，`run_shell_script` 返回带 console 捕获的 `AceRunReport`。

## 5. 详细设计

### 5.1 操作族

全部经 `PlatformCall` 调用，返回 `i32`。授权为一个能力位 `platform.shell`。符号名、实参顺序与错误码由 T-01 按真实树冻结；下表是意图。

| 操作 | 入 | 出 | 语义 |
|---|---|---|---|
| run | `cmd: StrView` | 槽位句柄 | 宿主执行命令并捕获输出，结果存入宿主侧槽位 |
| status | 句柄 | `i32` | 该次执行的退出码 |
| len | 句柄、流 | 字节数 | 流 1 为 stdout，2 为 stderr |
| read | 句柄、流、区间、内存区域 | 拷贝字节数 | 把结果字节写入来宾内存区域 |
| error | 句柄、区间、内存区域 | 拷贝字节数 | 宿主拒绝或失败时的诊断文本 |
| release | 句柄 | `i32` | 释放槽位 |
| export | `key: StrView`、`value: StrView` | `i32` | 导出环境变量 |

`exit(code)` 复用 sys 族已有的 `auto.platform.process.exit`。

### 5.2 资源上限与错误分类

- 每次捕获每个流上限 64 KiB，沿 sys 族 `spawn_with_output` 的既有上限。超限是具名错误，不把截断当成功。这个上限是否合适见 §10。
- 命令非零退出不是错误：`system()` 照常返回输出，退出码经 `system_status()` 可读。这与 AutoVM 上 `system()` 的既有语义一致。
- 宿主拒绝与宿主失败：操作返回负的错误码，诊断文本经 error 操作可读；包装以 `fail(...)` 终止求值。该次运行里宿主不再被调用。
- 未授权、句柄失效、重复释放、宿主重入沿用平台车道的既有具名拒绝。

### 5.3 `std::shell` 包装

纯 Auto 模块 `stdlib/ace/shell/shell.at`，身份为仓库文件逐字节内容。

| 函数 | 语义 |
|---|---|
| `system(cmd Str) Str` | 执行并返回 stdout，去掉末尾的换行 |
| `shell_query(cmd Str) Str` | 执行管道，返回结构化结果的 JSON 文本 |
| `shell_run(cmd Str) int` | 经 Shell 自身的输出路径执行，返回退出码 |
| `system_status() int` | 最近一次宿主执行的退出码 |
| `export(key Str, value Str) int` | 导出环境变量 |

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

### 5.5 执行契约

| 字段 | 内容 |
|---|---|
| 规则与边界 | AC-01～05。支持范围是 sys 装配 profile 下的 `app::main` 脚本。排除项见 §1 的非目标 |
| 实际路径 | 脚本调用 → `std::shell` 包装 → `PlatformCall` → `dispatch`（重入守卫、能力位）→ 账本槽位 → 后端 shell 方法 → 适配后端 → `ShellHost`。H1～H6 标为未实测 |
| 所有权与状态 | 槽位由本次运行的平台账本拥有。成功：run 开槽、read 读、release 关。拒绝：run 返回负码，不开槽。取消：回调返回后执行器观察标志。收尾：运行结束账本释放全部槽位，宿主在运行结束后收不到调用 |
| 区分性用例 | 合法对照是文本原样往返。错误实现有三类：把拒绝吞成空串；截断超限输出并报成功；回调后仍派发下一条操作。见 §6 的 V-04、V-05、V-07 |
| 判据与收口 | 判据是假宿主记录的调用序列、console 捕获的字节、`AceRunReport.outcome` 与账本的存活计数。work 阶段填收口证据；review 阶段独立重放 |

### 规范增量

| delta_id | 操作 | 目标 | 当前与交付规则 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-host.md` | 已验接口表新增 `auto.platform.shell.*` 族、`ShellHost` 与 `run_shell_script`；边界节注明每流 64 KiB 的捕获上限、同步执行于调用方线程、不改 `HostCall` | 给嵌入宿主（首先是 auto-shell）一个带文本返回的回调面 | AC-01～05 |
| SD-02 | modify | `docs/specs/ace-migration/m2-os-apps.md` | 984/SHELL 行补本计划的交付与证据指针 | 上游交接可定位 | AC-07 |

## 6. 测试设计

以下均为拟执行，尚未运行。新用例每条须在 10 秒内完成，含准备与清理；日常测试不调 rustc。固定组：`cargo t ace-av`、`cargo t ace-host`、`cargo t ace-facade`。若前端目录或 `host::validate` 有改动，补 `cargo t ace-source`。

| 用例 | AC / 不变量 | 输入或设置 | 入口 | 可观察的预期 | 断言与证据 | 覆盖边界 |
|---|---|---|---|---|---|---|
| V-01 | AC-01，结构准入 | 声明全部 shell 操作、签名正确的模块；另备签名错、缺能力位、未知符号三个变体 | `ace_av_core::host::validate` | 正确的通过；三个变体依次得 `host.signature`、`host.unauthorized`、`host.unknown-symbol` | 返回的错误码 | 本族 7 个操作 |
| V-02 | AC-02，文本往返 | 脚本 `print(system("echo hi"))`，假宿主返回 `hi\n`、状态 0 | 装配后的 packages 车道，假后端 | console 为 `hi\n`；`system_status()` 得 0 | console 捕获字节 | ASCII，单流 |
| V-03 | AC-02，多字节往返 | 假宿主返回含中文与 emoji 的 UTF-8，stderr 另有一段 | 同上 | stdout 与 stderr 的字节逐一相等 | 字节比较 | 不含非法 UTF-8 |
| V-04 | AC-03，拒绝不被吞 | 假宿主对某命令返回 `Denied("policy: blocked")` | `run_shell_script`，假宿主 | `AceOutcome::Diagnostic`，stage 为 `run`，消息含 `policy: blocked`；stdout 为空；假宿主的调用计数停在 1 | 结局与调用序列 | 单次拒绝 |
| V-05 | AC-03，超限 | 假宿主返回 64 KiB 加 1 字节 | 同上 | 具名错误，console 无截断输出 | 错误码 | 仅 stdout 超限 |
| V-06 | AC-04，账本拥有槽位 | 脚本开两个槽、释放一个；另备重复释放与未知句柄 | 车道执行 | 运行结束后存活槽位为 0；后两者得句柄失效的具名错误 | 账本存活计数 | 句柄上限不测 |
| V-07 | AC-04，回调后的取消 | 假宿主在 `run` 内部把请求的取消标志置位，脚本其后还有一次 `print` | `run_shell_script`，带标志的请求 | `AceOutcome::Cancelled`；取消后的 `print` 没有输出；宿主调用计数为 1 | 结局、console 字节数、调用序列 | 标志在回调内置位 |
| V-08 | AC-05，console 与回调同跑 | 脚本先 `print` 再 `system` 再 `print` | `run_shell_script` | 两段打印与回调结果都在 console；不出现 `ace.console/foreign-unsupported` | console 捕获 | 两个流 |
| V-09 | AC-05，最小授权 | 脚本调用未授权的 `auto.platform.file.*` 操作 | 同上 | `host.unauthorized`；适配后端没有把调用转给内部后端 | 后端调用计数 | 仅文件族 |
| V-10 | AC-05，重入 | 假宿主在 `run` 里再次调用 `run_shell_script` | 同上 | 内层得 `host.reentry` 的具名拒绝；外层照常结束 | 内层报告 | 单层重入 |
| V-11 | AC-05，导出与退出 | `export("K","V")` 后读回；`exit(3)` | 同上 | 假宿主收到键值；`av.exit`，消息含 3 | 调用记录、结局 | — |
| V-12 | AC-01，既有车道不受影响 | 不含 shell 操作的既有 sys 模块 | `cargo t ace-av` 既有用例 | 全部照常通过 | 固定组结果 | 既有用例 |
| V-13 | AC-06，仓外消费者 | 仓外 consumer 仅依赖两个公开 crate，跑一条用 `system` 的脚本 | `plan-artifacts/plan-1150/` 下的 consumer | 输出与 V-02 一致；另加一条宿主拒绝的反例 | consumer 输出 | Windows x64 |

**角色**（按 `AGENTS.md` §3 的强制独立复审）：

```text
实施：本会话（ZCode），在 D:/autostack/.wt/lang-1150/auto-lang，分支 plan-1150-dev。
独立复审：另一上下文，在同一工作树上重放 V-01～V-13；通过后进入合入。
收尾：合入者按 AGENTS.md §5，先 wt-guard 再清树。
```

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | shell 操作族按结构准入：正确签名通过，签名错、缺能力位、未知符号各得具名拒绝；既有 sys 模块的准入不变（V-01、V-12） |
| AC-02 | work | `system()` 返回与宿主 stdout 逐字节相同的文本并去掉末尾换行；`system_status()` 可读（V-02、V-03） |
| AC-03 | work | 宿主拒绝成为带诊断文本的运行错误，该次运行里宿主不再被调用；超限是具名错误而非截断成功（V-04、V-05） |
| AC-04 | work | 结果槽位由账本拥有，运行结束全部释放，失效句柄具名拒绝；回调返回后执行器观察取消标志，后续宿主操作不再派发（V-06、V-07） |
| AC-05 | work | `run_shell_script` 的签名不含 ACE 内部类型；console 与回调可同跑；未授权操作到不了后端；重入具名拒绝；导出与退出可用（V-08～V-11） |
| AC-06 | review | 独立重放 V-01～V-13，核对 AC-01～05、SD-01 与实现一致；未改 `HostCall` 与 MIR/ABC |
| AC-07 | merge | 规范落盘并合入 master；工作树经 wt-guard 清理；auto-shell PLAN-084 收到可定位的交付提交与接口说明 |

## 8. 执行步骤

着手实施时，先在当前工具的 TODO 面板登记这些任务 ID。实施工作树 `D:/autostack/.wt/lang-1150/auto-lang`，分支 `plan-1150-dev`（2026-11-28 已建，基面 master@`65e3fbd90`，组内 auto-down 兄弟为只读依赖）。证据放 `D:/autostack/plan-artifacts/plan-1150/`。

- [ ] T-01 冻结操作表并核实机制
  - owner_stage: work。在实施工作树里用不提交的探针逐条核实 §4 的 H1～H6，按真实树冻结操作族的符号、实参顺序、错误码，写回 §5.1。同时做 Design 62 §5 的两条有界探针（脚本车道动态记录、会话文本），结论作为阶段 2、3 立项的依据。关联 AC-01。
  - 关闭条件：H1～H6 各有实测结果；任何一条不成立且需要改指令形状时，停止并回到用户。
- [ ] T-02 实现 auto.platform.shell 操作族
  - owner_stage: work。依赖 T-01。在 `platform_io.rs` 加目录项、后端 trait 方法、账本槽位与分派臂；用例 V-01、V-03、V-05、V-06、V-07 以假后端落地。兑现 AC-01、AC-02（字节往返部分）、AC-03（超限）、AC-04。
- [ ] T-03 写 std::shell 包装并登记
  - owner_stage: work。依赖 T-02。新增 `stdlib/ace/shell/shell.at`，在 `stdlib.rs` 登记；经装配车道跑通用例 V-02、V-04、V-12。兑现 AC-02、AC-03。
- [ ] T-04 实现公开桥
  - owner_stage: work。依赖 T-03。新增 `crates/auto-lang-ace-host/src/shell_bridge.rs`：`ShellHost`、`ShellRun`、`ShellHostError`、`run_shell_script` 与适配后端；用例 V-04、V-08～V-11 以假宿主落地，并加一条仓内永久的嵌入 fixture。兑现 AC-03、AC-05。
- [ ] T-05 跑固定组并准备消费者验证
  - owner_stage: work。依赖 T-04。跑 `cargo t ace-av`、`ace-host`、`ace-facade`，必要时补 `ace-source`；在证据目录建仓外 consumer 跑 V-13。起草 SD-01、SD-02。兑现 AC-01～05 的最终证据。
- [ ] T-06 独立复审
  - owner_stage: review。基于冻结提交重放 V-01～V-13，核对 AC-01～05 与 SD-01、SD-02，并确认没有指令形状的改动。兑现 AC-06。
- [ ] T-07 合入与交接
  - owner_stage: merge。规范落盘，按 `AGENTS.md` §5 合入 master，wt-guard 后清树，向 auto-shell PLAN-084 交付提交号与接口说明。兑现 AC-07。

## 9. 复审记录

- 2026-11-28，`stage: new | plan_id: PLAN-1150 | plan_revision: 1 | outcome: pass | next: work/T-01`。依据 [Design 62](../design/62-ace-host-callback-lane.md) 与 auto-shell PLAN-084 的缺口表起草。§4 的六条机制是读源码的假设，由 T-01 核实；§6 的用例均未执行。实施与独立复审的角色见 §6。

## 10. 待澄清事项

- 捕获上限暂定每流 64 KiB，沿 sys 族既有先例。auto-shell 的真实脚本若需要更大的 `system()` 输出，要提高上限或改成分块读取；实施按 64 KiB 进行，由用户确认是否调整。
- `shell_query` 在本阶段返回 JSON 文本。按下标和字段名访问记录属 Design 62 阶段 2，等 T-01 的探针结论后立项。
- Design 62 阶段 2、3 的先后顺序按 auto-shell PLAN-084 的验收需要定：T-02 的余下部分先要阶段 2，T-03 先要阶段 3。
