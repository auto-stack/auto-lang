# Design 62 · ACE 宿主回调车道：Shell 宿主、脚本侧动态值与会话文本

2026-11-28，规划稿。承接 auto-shell 的 [PLAN-084](../../../../auto-shell/docs/plans/084-ace-av-script-pilot.md) 与其[设计 041](../../../../auto-shell/designs/041-ace-script-runtime.md)：`ash` 要把脚本执行从 AutoVM 换到 AV，脚本经 `system()`、`shell_query()` 等回调访问 Shell。PLAN-084 T-01 用真调用核对了本仓主线的公开嵌入接口，结论是所需的宿主回调、脚本侧动态值和会话文本都缺席。用户 2026-11-28 授权在本仓另起计划实施。本文记录取舍、分工与验收；支持状态以 current Spec 和正式交付为准。

## 1. 已实测的事实

来源：auto-shell PLAN-084 §8.3、§8.4（探针在 auto-lang `91c89c82` 主线上运行，auto-lang-ace-host 与两份公开契约此后未改动）。

| 事实 | 实测 |
|---|---|
| 公开 provider 车道的返回域只有标量 | `-> String` 得 `rust-import.owned-text`，`-> Vec` 得 `rust-import.owned-list`，结构体得 `rust-import.domain` |
| console 族宿主调用没有回值 | `HostCall` 为单实参、`Unit` 返回；本仓 PLAN-982 §9 第 52 轮为 `read_line()` 得出同一结论 |
| 公开会话只携带 int/bool | 字符串字面量得 `string literal … is not part of this source profile` |
| 脚本车道没有动态记录 | `rows[0].name` 在 sys 车道不可用；记录字段视图只能被 `.len()` 消费 |
| 公开入口不接收宿主后端 | `run_sys_script` 只装配 argv 窄面，内部固定使用 `Win32PlatformIo` |

本仓已有的相关记录：`docs/plans/KNOWN-DEBT-AND-RISKS.md` 登记了多字段宿主返回的债务；`docs/specs/ace-migration/m2-sessions.md` 把会话求值域登记为 int/bool。

## 2. 取舍：走平台操作车道，不改指令形状

本仓有三条宿主调用通道，承载能力不同：

| 通道 | 现状 | 已承载 |
|---|---|---|
| `HostCall`（`auto.console.*`） | 单实参、`Unit` 返回。指令形状牵动 MIR、ABC 编解码、校验、降级、执行器、所有权分析、缓存指纹和原生发射 | 仅打印 |
| `PlatformCall`（`auto.platform.*`） | 多实参（`i32`、`StrView`）、`i32` 返回、句柄账本、调用与运行字节预算、按操作授权、取消标志。后端由 `PlatformIoBackend` 提供，默认每个操作具名拒绝 | 文件、环境、进程、网络、时钟。sys 标准库的 `read_text`、`spawn_with_output` 靠它把宿主文本送回脚本 |
| foreign provider（`use.rs`） | `&str` 入，`i32`/`bool`/`Option<i32>` 出；注册时调 rustc；不与 console 组合 | 标量 FFI |

**决定**：Shell 宿主回调作为平台操作车道上的新操作族 `auto.platform.shell.*`，由嵌入宿主提供的后端服务，纯 Auto 包装把结果拼回脚本值。不改 `HostCall` 的指令形状，不动 MIR/ABC ISA。理由：所需的每个能力（文本入、文本出、多实参、授权、预算、取消）在这条车道上都已交付并有用例；新增操作族有 PLAN-973、974、982 的先例可循。

`HostCall` 的泛化留作本设计之外的事项：只有阶段 2 或 3 的探针表明平台操作路线不够用时，才回到 ISA 评审。

## 3. 阶段划分

| 阶段 | 交付 | 承接 PLAN-084 的缺口 | 状态 |
|---|---|---|---|
| 1 | Shell 宿主回调车道：操作族、`std::shell` 包装、公开桥与取消传导 | ACE-CB-1、ACE-CB-2 | 本设计的首个计划 |
| 2 | 脚本车道的动态记录：`rows[0].name` | ACE-REC-1 | 待阶段 1 的探针结论后立项 |
| 3 | 可携带文本的会话、会话内回调、执行中可观察的取消 | ACE-SES-1、ACE-SES-2 | 同上 |

不在本设计内：完整旧脚本方言的兼容（auto-shell PLAN-084 §1 另行验收）、指令步数预算的请求面调整（ACE-LIM-1）。

## 4. 阶段 1 契约

### 4.1 操作族

全部经 `PlatformCall` 调用，返回 `i32`，授权为一个能力位 `platform.shell`，预算沿用平台车道的每次调用 64 KiB、每次运行 1 MiB。

| 符号 | 实参 | 结果 | 语义 |
|---|---|---|---|
| `auto.platform.shell.run.v1` | `cmd: StrView` | 句柄 | 宿主执行命令并捕获输出，结果存入宿主侧槽位 |
| `auto.platform.shell.status.v1` | 句柄 | `i32` | 该次执行的退出码 |
| `auto.platform.shell.len.v1` | 句柄、流 | 字节数 | 流 1 为 stdout，2 为 stderr |
| `auto.platform.shell.read.v1` | 句柄、流、区间、区域 | 拷贝字节数 | 把结果字节写入来宾内存区域 |
| `auto.platform.shell.error.v1` | 句柄、区间、区域 | 拷贝字节数 | 宿主拒绝或失败时的诊断文本 |
| `auto.platform.shell.release.v1` | 句柄 | `i32` | 释放槽位 |
| `auto.platform.shell.export.v1` | `key: StrView`、`value: StrView` | `i32` | 导出环境变量 |

符号名、实参顺序与错误码在计划的首个任务里按真实树冻结。`exit(code)` 复用 sys 族已有的 `auto.platform.process.exit`。

### 4.2 `std::shell` 包装

纯 Auto 模块 `stdlib/ace/shell/shell.at`，身份为仓库文件逐字节内容，沿 sys 系的冻结纪律：

| 函数 | 语义 |
|---|---|
| `system(cmd Str) Str` | 执行并返回 stdout，去掉末尾换行 |
| `shell_query(cmd Str) Str` | 执行管道，返回结构化结果的 JSON 文本 |
| `shell_run(cmd Str) int` | 经 Shell 自身的输出路径执行，返回退出码 |
| `system_status() int` | 最近一次宿主执行的退出码 |
| `export(key Str, value Str) int` | 导出环境变量 |

宿主拒绝或失败时，包装以 `fail(...)` 终止求值，消息带宿主的诊断文本。这样一次拒绝就是一次运行错误，由入口契约报告，而不是被吞成空串。

### 4.3 公开桥

`auto-lang-ace-host` 新增宿主 trait 与入口，签名里不出现任何 ACE 内部类型：

```rust
pub struct ShellRun { pub status: i32, pub stdout: Vec<u8>, pub stderr: Vec<u8> }
pub enum ShellHostError { Denied(String), Failed(String) }
pub trait ShellHost: Send {
    fn run(&mut self, cmd: &str) -> Result<ShellRun, ShellHostError>;
    fn export(&mut self, key: &str, value: &str) -> Result<(), ShellHostError>;
}
pub fn run_shell_script(request: &AceRequest, host: &mut dyn ShellHost) -> AceRunReport;
```

`run_shell_script` 沿 `run_sys_script` 的装配与授权纪律：应用模块加 `std::shell` 及其依赖模块，入口为 `app::main`；按请求授予 console 能力位，并授予 `platform.shell`；执行时用内部的适配后端把 `auto.platform.shell.*` 转给 `host`，其余平台操作保持具名拒绝。console 与回调在同一次执行里可用。

### 4.4 线程、取消与关闭

同步执行，全部在调用方线程。宿主回调不可重入：`ProviderScope` 的重入守卫对 shell 族同样生效。取消沿用请求里的宿主标志：宿主自己持有同一个标志，在回调内部自行检查；执行器在步与调用边界观察它。公开会话面不变。

### 4.5 规范落点与验证

- `docs/specs/ace-migration/m2-host.md` 的已验接口表新增 shell 族；`m2-os-apps.md` 的 984/SHELL 行补证据。
- 固定组：`cargo t ace-av`、`cargo t ace-host`、`cargo t ace-facade`。操作族用假后端测，桥用假宿主测，并补一条仓外消费者 fixture。
- 消费者验收在 auto-shell PLAN-084：文本捕获与权限拒绝的 V-01、V-02 相关断言。

## 5. 阶段 2 与 3：已知约束与待决项

以下为读源码所得的约束，机制尚未实测。阶段 1 的首个任务带两条有界探针，结论作为后续立项的依据。

**脚本车道的动态记录**。ACE 前端已有动态值的先例，但都不在脚本车道：`std::json_auto` 有动态 JSON 树，方法为 `get(key)`、`as_str()`；AGE 包面有 `List<Dyn>`、按下标取值、按字段名取值与文本插值（PLAN-120、PLAN-1149）。sys 车道里带类型的记录列表可以经 `.get(i)` 取元素，但字符串字段视图须显式克隆才能当文本用，下标写法不可用。阶段 2 要回答的是：把哪一种动态值模型引入脚本车道，`shell_query` 才能返回可按下标和字段名访问的记录。

**会话文本**。参考会话的变量携带是文本式的：求值前把携带值作为字面量写进前导，所以只支持 int/bool。会话执行不接 console、后端或授权。阶段 3 需要：会话车道采用含文本的 profile；前导能注入字符串字面量；执行面接入 console 与 shell 操作；同步求值的取消在执行中可被观察，而不只在入口预检。

## 6. 执行顺序

阶段 1 立即为独立计划并实施，它不依赖阶段 2、3 的结论。阶段 1 的探针结论回来后，再为阶段 2、3 分别立项；两者的顺序按 auto-shell PLAN-084 的验收需要定，T-02 的余下部分先要阶段 2，T-03 先要阶段 3。每个计划走本仓的标准流程：独立工作树实施、独立复审、合入 master。
