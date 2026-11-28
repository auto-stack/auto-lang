# Design 62 · ACE 宿主回调车道：Shell 宿主、脚本侧动态值与会话文本

2026-11-28，规划稿。承接 auto-shell 的 [PLAN-084](../../../auto-shell/docs/plans/084-ace-av-script-pilot.md) 与其[设计 041](../../../auto-shell/designs/041-ace-script-runtime.md)：`ash` 要把脚本执行从 AutoVM 换到 AV，脚本经 `system()`、`shell_query()` 等回调访问 Shell。PLAN-084 T-01 用真调用核对了本仓主线的公开嵌入接口，结论是所需的宿主回调、脚本侧动态值和会话文本都缺席。用户 2026-11-28 授权在本仓另起计划实施。本文记录取舍、分工与验收；支持状态以 current Spec 和正式交付为准。

> 2026-11-28 第 2 版。[PLAN-1150](../plans/archive/1150-ace-host-shell-callback-lane.md) 的 T-01 推翻了第 1 版的两处前提，机制与阶段划分随之修订；第 1 版的推理保留在 §7。

## 1. 已实测的事实

来源：auto-shell PLAN-084 §8.3、§8.4，以及 PLAN-1150 §4 的 T-01 记录。

| 事实 | 实测 |
|---|---|
| 公开 provider 车道的返回域只有标量 | `-> String` 得 `rust-import.owned-text`，`-> Vec` 得 `rust-import.owned-list`，结构体得 `rust-import.domain` |
| console 族宿主调用没有回值 | `HostCall` 为单实参、`Unit` 返回；本仓 PLAN-982 §9 第 52 轮为 `read_line()` 得出同一结论 |
| 执行器已有返回真实值的宿主原语族 | `av.rs` 的 `PlatformCall` 分支在查平台操作表之前分派 `json.value/1` 与 `widget.host/1`：结果把 `Str`、`Object`、`List` 或标量写回槽位，宿主错误带消息成为 `ExecOutcome::Error` |
| 动态值支持按下标和字段名访问 | AGE 包车道里 `json.parse` 的结果可以 `rows[0].name`；Dyn 上没有 `.len()`，不能 `for … in`；缺成员读是运行期陷阱 |
| 普通 Auto 车道接近 ash 的脚本方言 | 顶层语句、无类型函数、闭包、f-string 可用；列表字面量与部分字符串方法不可用 |
| sys 装配车道不适合当脚本宿主 | 没有 `fail`；包装带出传递的能力位要求；带类型记录的字段不能当文本用 |
| 公开会话只携带 int/bool | 字符串字面量得 `string literal … is not part of this source profile` |
| 公开入口不接收宿主对象 | `run_sys_script` 只装配 argv 窄面，内部固定使用 `Win32PlatformIo` |

本仓已有的相关记录：`docs/plans/KNOWN-DEBT-AND-RISKS.md` 登记了多字段宿主返回的债务；`docs/specs/ace-migration/m2-sessions.md` 把会话求值域登记为 int/bool。

## 2. 取舍：返回真实值的宿主内建目录，不改指令形状

本仓有三条宿主调用通道，承载能力不同：

| 通道 | 现状 | 已承载 |
|---|---|---|
| `HostCall`（`auto.console.*`） | 单实参、`Unit` 返回。指令形状牵动 MIR、ABC 编解码、校验、降级、执行器、所有权分析、缓存指纹和原生发射 | 仅打印 |
| `PlatformCall` 上的平台操作（`auto.platform.*`） | 多实参、`i32` 返回，文本靠内存区域拷贝；每用一个 sys 包装就带出它的能力位要求 | 文件、环境、进程、网络、时钟 |
| `PlatformCall` 上的宿主原语族（`json.value/1`、`widget.host/1`） | 源级目录把调用名映射到固定符号；执行器在平台操作表之前分流，参数取 `Value`，结果把真实值写回槽位；宿主错误带消息 | JSON 值；AGE 宿主内建，如 `code_editor_text(str) -> StrOwned` |

**决定**：Shell 宿主回调做成第三行那样的新族 `shell.host/1`，仿 `widget.host/1`。理由：所需的每个能力都是第三行已经交付并有用例的——文本入、文本或结构化值出、多实参、按能力位授权、取消标志、带消息的宿主错误。它不需要内存区域拷贝，不新建宿主侧槽位，也不引入包装层的传递授权。

`HostCall` 的泛化仍留作本设计之外的事项。平台操作车道不加 shell 操作族：T-01 实测它在三处不适合这个用途（§7）。

## 3. 阶段划分

| 阶段 | 交付 | 承接 PLAN-084 的缺口 | 状态 |
|---|---|---|---|
| 1 | `shell.host/1` 内建目录、公开入口 `run_shell_script`；记录以动态值交付 | ACE-CB-1、ACE-CB-2、ACE-REC-1 | 已交付：[PLAN-1150](../plans/archive/1150-ace-host-shell-callback-lane.md)，2026-11-28 合入 master（`f217fe68e`） |
| 2 | 可携带文本的会话、会话内回调、执行中可观察的取消 | ACE-SES-1、ACE-SES-2 | 阶段 1 已落地，待立项 |

第 1 版把「脚本车道的动态记录」单列为阶段 2。T-01 实测动态值的访问写法在前端已支持，所以它并入阶段 1，由 `shell_query` 返回 `Dyn` 交付。是否在普通 Auto 的纯源码入口同样可用，是阶段 1 留下的唯一未决项。

不在本设计内：完整旧脚本方言的兼容（auto-shell PLAN-084 §1 另行验收）、指令步数预算的请求面调整（ACE-LIM-1）、Dyn 上的 `.len()` 与 `for … in`。

## 4. 阶段 1 契约

细节、用例与收口条件在 [PLAN-1150](../plans/archive/1150-ace-host-shell-callback-lane.md) §5～§7。这里只记对外可见的形状。

内建目录，能力位 `shell.host/1`，符号形如 `auto.shell.<verb>.v1`：

| 脚本里的调用 | 出 |
|---|---|
| `system(cmd)` | `StrOwned`，stdout，去掉末尾换行 |
| `shell_query(cmd)` | `Dyn`，记录列表；每条记录是对象，可 `rows[0].name`。记录的 JSON 由宿主的 `query` 交回，默认取 `run` 的 stdout |
| `shell_run(cmd)` | `I32`，经 Shell 自身的输出路径执行：宿主捕获，执行器把两条流写进 console |
| `system_status()` | `I32`，宿主经 `last_status` 报告的最近一次执行的退出码 |
| `export(key, value)` | `I32` |
| `exit(code)` | `Unit`，`ExecOutcome::Exit { code }` |

- **名字的归属**：这些是裸名。脚本自定义的同名函数优先；能力位未请求时目录不参与解析。
- **错误**：宿主拒绝或失败成为带宿主文本的运行错误，该次运行里宿主不再被调用。命令非零退出不是错误。
- **取消与线程**：同步，调用方线程。分派前查取消标志；宿主自己持有同一个标志，在回调内部自行检查。回调不可重入。
- **上限**：文本每次调用 1 MiB，沿 `json.value/1`；超限是资源拒绝。
- **公开入口**：`auto_lang_ace_host::shell_bridge::run_shell_script(&AceRequest, &mut dyn ShellHost)`（crate 根没有再导出），签名里没有 ACE 内部类型。`ShellHost` 的方法是 `run`、`last_status`、`query`（默认 `query_from_run`，覆写按名回退）与 `export`。

规范落点是 `docs/specs/ace-migration/m2-host.md` 与 `m2-os-apps.md` 的 984/SHELL 行。

## 5. 阶段 2：已知约束与待决项

以下为读源码所得的约束，机制尚未实测。阶段 1 落地后立项时带一条有界探针。

**会话文本**。参考会话的变量携带是文本式的：求值前把携带值作为字面量写进前导，所以只支持 int/bool。会话执行不接 console、宿主内建或授权。阶段 2 需要：会话车道采用含文本的 profile；前导能注入字符串字面量；执行面接入 console 与 `shell.host/1`；同步求值的取消在执行中可被观察，而不只在入口预检。

## 6. 执行顺序

阶段 1 是 [PLAN-1150](../plans/archive/1150-ace-host-shell-callback-lane.md)，不依赖阶段 2 的结论。阶段 1 落地后，auto-shell PLAN-084 先做 T-02 的余下部分，同时为阶段 2 立项。每个计划走本仓的标准流程：独立工作树实施、独立复审、合入 master。

## 7. 第 1 版的推理（已被 T-01 修正）

第 1 版打算让 Shell 回调作为平台操作车道上的新操作族 `auto.platform.shell.*`，由纯 Auto 模块 `std::shell` 把结果拼回脚本值，并把「脚本车道的动态记录」单列为阶段 2。PLAN-1150 的 T-01 用仓外探针实测后否定了这条路：

- sys 装配车道没有 `fail`，包装无法以消息终止求值。
- sys 包装带出传递的能力位要求，缺一个就整次运行被拒。
- 带类型记录的字符串字段连 `.clone()` 之后也不能参与拼接，所以在那条车道上记录当不了文本。
- 执行器已有返回真实值的宿主原语族，动态值的下标与成员读在前端已支持。

当时保留的判断仍然成立：不改 `HostCall` 的指令形状，不动 MIR/ABC ISA。
