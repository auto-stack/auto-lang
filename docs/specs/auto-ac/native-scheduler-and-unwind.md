# 原生调度路由与错误展开（语言源原生车道的两族加法）

> Status: delivered（PLAN-1170，2026-11-30）。Owner: `experimental/ace/crates/native`
> (`ace-native`) 的 Language 臂。决策与取舍见 [Design 68](../../design/68-ac-native-scheduler-and-unwind.md)。
> 取代 [language-native-lane.md](language-native-lane.md) §5 中「调度族不接入」「`mn.invoke`
> 保持具名拒绝」「float 打印具名拒绝」三条边界；其余边界不变。

## 1. 调度路由

- **触发**：语言 lowering 产出的模块含 `Sched*` 指令，且不含 closure/容器指令（那两种
  模块仍走 closures/collections 车道）。带错误边缘的调度模块同样走本路由（此前 `task`
  体内的 `fail` 会把模块判为 collections 并死在 `SchedGo` 上）。
- **发射**：`LowerMode::Language` + PLAN-1067 lane 表（`sched_callees_for(module, language=true)`）；
  每个单元用语言私有 ABI（Unit 无返回形状）。调度单元契约（callee 表、spawn thunk、
  `mn.sched.runtime/1`、带 drain 的启动包装层、`sched.leak` 72）原样沿用，**不新造调度运行时**。
- **值面**：`SchedVal` 三（四）tag——0 i32、1 bool、2 owned text、**3 宽整数（加法）**。
  普通 Auto 把 `on { n int -> … }` 的消息类型定为 I64（调度 profile 为 I32），tag 3 只在
  语言调度路由发射；PLAN-1067 调度车道的三 tag 面冻结不变。
- **链接**：调度静态库（内嵌 owned-text 运行时）+ 带 net 的平台 shim（库的 net 模块引用
  平台状态符号）+ console shim；包装层执行 `mn_sched_drain` 与 net drain。
- **入口**：i32 族入口结果即 exit；Unit 入口 exit 0；drain 残留非零即 72。

## 2. 未捕获语言错误的观测面

语言配方（`ac/mir-native-language-v1`）下，未捕获的语言错误通过一条**程序写不了的通道**报告，
worker 据此给出 `diagnostic {code: "lang.error", message}`，父侧映射到 `run` 阶段。保证的范围见本节
末尾的「能力边界」。

1. **退出码 73**（`LANG_ERROR_EXIT_CODE`），只有语言车道的错误出口帮助函数调用；
2. **stderr 末行** `MN-LANG-EXIT <nonce>`，`nonce` 是 worker 每次请求生成的 64 位随机数
   （splitmix64 于时钟、pid、进程内计数与协议 nonce），只存在于 worker 进程和本次发射的目标里：
   通用/collections/closures 车道把它作为数据常量嵌进每次链接重新发射的 shim 对象；调度语言
   路由由启动包装层在入口运行前调用加法的 `mn_sched_lang_nonce_set` 交给调度运行时。它不进
   源码、环境变量和命令行，但它**确实以常量存在于被链接程序自身的映像里**（shim 对象 / 调度包装层
   的立即数）；
3. 帮助函数在 `ExitProcess(73)` 之前最后打印消息行与该尾行——此时程序代码已不再运行，既不能
   伪造也不能压掉尾行。

worker 规则：exit 为 73 且 stderr 最后一个非空行等于本次请求的尾行（nonce 为 0 时什么都不判），
消息取尾行之前最近的一条传输行并去掉前缀（`MN-LANG-ERROR: ` 语言车道 / `sched: ` 调度语言
路由）——cell 车道在两者之间还会打印退出审计行，所以不要求紧邻。

**不是 `lang.error` 的情形**（均有测试钉住）：普通 trap 的 exit 70；程序自己 `return 73` 并打印
伪造的消息行、固定的 `MN-LANG-EXIT 1`、或任意硬编码随机数的尾行；尾行夹在中间其后还有程序
输出；随机数差一位。PLAN-1067 调度车道的 `mn_sched_fail` 保持 exit 70、无尾行。

**能力边界**：随机数是程序映像里的明文常量，所以上述保证只对**读不了自身进程和文件**的程序成立。
嵌入随机数的链接（带错误边缘的通用/collections/closures 链接；调度语言路由的全部链接）因此按名拒绝
能读自身映像的平台能力——`platform.mem`、`platform.file`（含 `file.path`）、`platform.process`
（含 `argv`）——拒绝码 `mn.unsupported.native.lang-error-channel`。console/1、时钟、环境、熵等其余
平台能力不受影响（时钟能力理论上可缩小随机数的时间候选范围，但随机数还混入了进程号、进程内计数与
协议 nonce，且伪造只有退出前的唯一一次机会）；不带错误边缘且不走调度路由的程序不嵌入随机数，也不受此
限制。（第三轮独立复审
发现：带这些能力的程序能读自己的命令行并打开留在 workdir 里的自身 exe。）

设计沿革（Design 68 §3）：先靠 stderr 首行（程序可打印）→ 专用退出码（程序可返回）→
带每请求随机数的尾行；三者都是独立复审发现的。

## 3. 错误展开（`Invoke` / `Raise` / `LangFail`）

方案是**失败值 + 显式分支**（无 SEH / landing pad），只在 Language 臂且模块确有错误边缘
（`Invoke`/`Raise`/`LangFail`）时启用；无错误边缘的模块输出字节不变，越界读仍是 trap 70。

- **错误记录**：每线程 24 字节 `{flag, ptr, len}`，经唯一导入 `mn_lang_error()` 取址。
  通用/collections/closures 车道由 shim 对象提供静态记录；调度路由转发到调度运行时的
  线程局部记录（任务跑在 OS 线程上）。
- **`LangFail`**：把 owned-Str 消息放进记录、置 flag，按本函数签名返回零值。
- **`Raise`**（同帧 `fail`）：消息 move 到 handler 槽（源槽清零）后跳 `target`，不涉运行时。
- **`Invoke`**：flag 置位 → 清 flag、消息写入 `message` 槽、清零 invoke 结果槽、跳 `unwind`；
  否则跳 `normal`。可失败指令之后的类型/结果检查在失败挂起时跳过。
- **传播**：失败在被调帧的**调用点**就离帧（不等 `Return`）——未被保护的 `Call` 之后查
  flag，置位则跳到失败出口；且每个 `Return` 再查 flag；置位则带 flag 返回零值，失败上浮到
  最近的 `Invoke`。（复审发现并修复：通用/调度路由此前只在 `Return` 与 `Invoke` 处查，
  task 驱动帧里失败调用之后的语句会继续执行。）
- **handler 下的越界**：有错误边缘的程序里，`ListGet`/`ListPlace` 越界按 AV 文案
  （`IndexError: index {i} out of range`）成为语言错误，浮到最近 handler 或离帧。
- **未捕获**：启动包装层在入口返回后查记录，置位则打印 `MN-LANG-ERROR: <message>` 并
  `ExitProcess(70)`（§2）。错误边缘程序关闭 text 运行时的逐操作 trace（加法开关
  `ac_rt_trace_ops`，默认开；退出审计读的汇总行不受影响），保证标记行是 stderr 首行。
- **已展开的可失败指令**：`Call`、`CallClosure`、列表越界。`ListGet`/`ListPlace` 之外的
  通用车道形状、`ForeignCall`、`HttpCall`、`SchedAwait` 在 `Invoke` 下是具名拒绝。
- **单元身份**：错误边缘程序的每个单元在 cache 轴上加 `;langerr=1`。

**与 AV 的已知差**：模块只要声明了 task，其中任何 try/catch（不限于 task 体内）在调度
路由都是具名拒绝 `lower.intrinsic`（通用槽计划不收 Variant 槽）；并发 task handler 的
stdout 顺序不确定（`av.parity.1090.typed-handle-return` 的 ac-direct 探针只钉 exit，
AV 侧为 `one
two`）；恢复路径（`restore_collections`、closures 增量会话）未设包装层开关，未捕获
错误在恢复运行上可能以零结果退出（未演练）。

## 4. 具名边界（本规范不承诺）

| 边界 | 理由 |
|---|---|
| future / deferred await / detach（`__sched_future_*`、`__sched_await_deferred_*`、`__sched_detach`） | 调度运行时没有 future 单元；PLAN-1067 车道同样不发射 |
| singleton actor（`#[single]`） | `lower.sched-singleton`：运行时无单例邮箱 |
| RecordView 形参跨调度交接 | `native.sched-value`：不在值面 tag 内 |
| 在 future 句柄上 `go`（`av.parity.1090.late-reply`） | 同 future 族：`__sched_*` 经 closures 单元路径具名拒绝 |
| 未回复的 ask | **已闭合（PLAN-1223，2026-12-04）**：`sched-runtime` 在 `mn_sched_recv` 入口与 `mn_sched_stopping` 排空后调用 `close_unreplied_port` 将挂起 `reply_port`（`state == 0`）翻转为 `3`（`E_REPLY_CLOSED`）并唤醒；语言路由报告 `closed without replying`（`av.parity.1090.unreplied` 通过） |
| closures 车道 owned 元素 place | **已闭合（PLAN-1223，2026-12-04）**：`closures_lower.rs` 对齐 `av.aggregates/1` `MirType::Place(p)` 准入并移植 `ListFieldView`（`mn_coll_list_peek` + `mn_coll_field_get` + `mn_coll_drop`/`mn_coll_str_to_owned`/`mn_coll_move`），`filter-text-owned` / `owned-list-items` 等通过，live 审计为 0 |
| `Dyn(List)` 动态下标读写（`ObjectGet`/`ObjectSet`） | 需要新的 lowering 与运行时帮助函数（动态 trap 语义另归） |
| `D-1163-02` 生成器/变体状态 `code 24`（7 行） | **已闭合（PLAN-1223，2026-12-04）**：`mn_coll_variant_project` 仅在唯一引用 `(*p).refs == 1` 时置 `moved`，保留独占 `VARIANT` double-move trap 24 同时消除共享 `TAGGED` 节点状态污染（`14_generators/yield-close.case.ad` 7 行通过）；`boxed nil code 30` 仍按实测码记档 |
| `sched-platform` 真实 PE 端口 | **已验（PLAN-1223，2026-12-04）**：`sched_m2_1067` 实证 `platform.net` 真实 PE（`net_tcp_listen(0)` / `net_tcp_local_port` / `net_tcp_close`）exit 42，并由 `host.unauthorized` 与 `mn.unsupported.native.lang-error-channel` 负控护卫 |
| `str.to_lower()` | 原生面未实现（大写为全 Unicode） |
