# Design 68 · AC 原生语义面：语言调度路由、错误展开与剩余指令的加法决策

2026-11-30，PLAN-1170 的决策记录（T-01 产物）。承接 [Design 64](64-cst-language-native-bridge.md)
与 [PLAN-1163](../plans/archive/1163-ace-cst-language-native-bridge.md) 冻结的 359 条具名缺口。
本文只记录**实测事实与取舍**；已实现声明以 current Spec（[language-native-lane.md](../specs/auto-ac/language-native-lane.md)、
[native-scheduler-and-unwind.md](../specs/auto-ac/native-scheduler-and-unwind.md)）与计划验收记录为准。
纪律沿用 Design 64 §3：不改 `MirInstr` 形状、不改 AV/A2R/Gen1 判据、新能力只走加法通道。

## 1. 分母（T-01 实测，冻结）

`case-ac-language-parity` 直接 AC 视图 623 行 = **264 行非缺口**（254 行运行 + 10 行结构性
忽略：`legacy-*`/`vm-stdout` 检查不属 ac-direct）+ **359 行具名缺口**。359 行按**实测首失败**
（真实 worker，`ac/mir-native-language-v1`）分类，互斥且守恒：

| 类 | 行数 | 含义 | 归属 |
|---|---|---|---|
| A1 调度 | 44 | 语言 lowering 已产出 `Sched*`，native 三处具名拒绝 | 本计划 T-02 |
| A2 错误展开 | 19 | `Invoke`/`Raise` 终止子（`mn.invoke`） | 本计划 T-03 |
| A3 闭包+容器 | 22 | closures 车道不收 List/Variant 类型 | 本计划 T-04 |
| A4 指令 | 28 | StrFind/StrTrim/StrUpper/ListFieldView/owned FieldGet/text.scan/function-kind/`collections-closure` | 本计划 T-05 |
| A5 float 打印 | 4 | console/1 无 F32/F64 文案 | 本计划 T-05 |
| A6 准入 | 9 | `mn.admit.runtime-value`/`mir.profile-type`/`use-after-move` | 本计划 T-05 |
| C trap 分歧 | 5 | `D-1163-02`（native trap 70 vs AV 42） | 本计划裁定 |
| B 前端 | 178 | `mn.unsupported.frontend`（source.undefined/cte/nested-fn/nil-op…） | 前端面计划（1171，待立） |
| D 面域 | 6（单文件） | N1/N3/F1 | PLAN-1164 |
| E 多文件 | 28 + 12 | packages/`use`/C2/C4 | 1171 / 1164 |

计划稿估算的「A ≈ 102」是按 1163 归档轮的语料 skip 文本统计；本表以逐行实测为准（A+C = 131）。

## 2. 调度（T-02）决策

**事实**：语言 lowering 对 `task`/`go` 源产出的 `SchedSpawn{callee,…}` 与 `d___task_<Name>` 驱动
函数和 PLAN-1067 调度车道同形（同一条 `sched_instr_of`），MIR profile 同为 `av.closures/1`，
不存在 `.is_task` 标志或任务序言差异。三处拒绝都只是**路由**：

1. 通用车道（无 closure/容器指令）在 `LowerMode::Language` 下拒绝 `Sched*`；
2. closures 单元路径在 `closures_unit_declare_intrinsic` 拒绝 `__sched_*`；
3. collections 车道 `admit` 不收 `SchedStopping`。

**决策 D-1170-01（路由）**：含 `Sched*` 且无 closure/容器指令的语言模块走调度发射
（`LowerMode::Language` + PLAN-1067 lane 表 + 调度静态库 + 带 drain 的启动包装层）。
不新造调度运行时；调度单元契约（callee 表、thunk、drain、`sched.leak` 72）原样沿用。

**决策 D-1170-02（值面加法）**：普通 Auto 把 `on { n int -> … }` 的消息类型定为 **I64**
（调度 profile 是 I32），而 `SchedVal` 只有 i32/bool/text 三个 tag。加法新增 **tag 3 = 宽整数**
（载荷字原样传递，无 owned 字节）；仅语言调度路由发射，PLAN-1067 车道的三 tag 面冻结不变。
`SchedVal` 的三字形状本就为此留口（"keeps the ABI open for the typed/payload surface"）。

**决策 D-1170-03（入口与链接）**：语言路由的 callee 表用语言私有 ABI（Unit 无返回形状），
启动包装层支持 Unit 入口（exit 0，除非 drain 残留）；调度库内嵌 owned-text 运行时，其 net
模块引用平台状态符号，故语言调度路由恒链入带 net 的平台 shim 并执行 net drain。

**具名边界（不转 PASS，理由均为运行时能力而非接线）**：

| 边界 | 行数 | 理由 |
|---|---|---|
| future / deferred await / detach（`__sched_future_*`、`__sched_await_deferred_*`、`__sched_detach`） | 12 | 调度运行时没有 future 单元；`SchedFuture`/`SchedDetach` 在 PLAN-1067 车道同样不发射。需要新的运行时能力，违反「不新造调度运行时」 |
| singleton actor（`#[single]`） | 1 | `lower.sched-singleton`：运行时无单例邮箱 |
| RecordView 形参跨调度交接 | 1 | `native.sched-value`：方法接收者视图不在三（四）tag 值面内 |
| 未回复的 ask | 1 | 运行时无「处理器退出且未 reply」检测，原生面阻塞到截止；AV 报 `lang.error` |

## 3. 错误展开（T-03）决策

**事实**（代码核对）：`Invoke{normal, unwind, message}` 紧跟在可失败指令（`Call`/`CallClosure`/
`ListGet`/`ListPlace`/`ForeignCall`/`HttpCall`/`SchedAwait`）之后；`Raise{message, destination,
target}` 是**同帧**控制流（`fail(...)` 在本帧 try 内），unwind 块本身只做 `BorrowEnd` + 置
exit-kind=4 + 跳 handler 出口；跨帧传播是 AV 的 `unwind_to_invoke`（弹出被调帧、清零 invoke
结果槽、把 owned-Str 消息写入 handler 槽）。原生面今天对 `LangFail` 直接 exit 70。

**决策 D-1170-04（失败值 + 显式分支，不用 landing pad / SEH）**：

1. **错误单元**：每线程一个 24 字节错误记录 `{flag, ptr, len}`，由所链运行库提供访问器
   （通用车道为静态单元，调度路由为线程局部——任务在 OS 线程上跑，静态单元会串扰）。
2. **`LangFail`**：把消息 (ptr,len) 移入错误单元、置 flag，按本函数签名返回零值；消息槽
   不参与退出清扫（责任转移给捕获方）。
3. **`Raise`**：同帧，把消息槽 move 到 `destination` 槽后跳 `target`，不涉及运行时。
4. **`Invoke`**：读 flag——置位则清 flag、把 (ptr,len) 写入 `message` 槽、清零 invoke 结果槽、
   跳 `unwind`；否则跳 `normal`。
5. **未捕获传播**：模块内存在任何 `Invoke`/`Raise`/`LangFail` 时，每个 `Return` 先查 flag，
   置位则不改 flag、返回零值——失败沿调用链上浮到最近的 `Invoke`，到入口仍未清除即未捕获：
   启动包装层以语言错误出口（exit 70 + 机器可读标记行）结束。
6. **可观察面**：语言配方把「exit 70 + 语言错误标记」与调度运行时的语言错误传输
   （`mn_sched_fail` 的 `sched: ` 诊断行）报告为 `run/lang.error` 诊断；其余 exit 70（原生
   trap：越界、除零等未被 `Invoke` 保护的失败）保持进程 exit 判定，不冒充 `lang.error`。
7. **启用条件**：仅 Language 臂，且仅当模块确有错误边缘；无错误边缘的模块字节不变。
   AV/Gen1/标量/Stateful/调度（PLAN-1067）车道零改动。

**实施补记（T-03）**：设计未写明、实施时定下的四点——(a) 失败在被调帧的**调用点**即离帧
（不等 `Return`；否则被调帧的零结果单元会先被类型检查打成 trap）；(b) 失败挂起时跳过调用后的
结果检查；(c) cell 车道的记录持有消息的**副本**（`mn_coll_lang_put` 释放源节点，否则 live 审计不过）；
(d) 有错误边缘的程序里，越界在任何位置都成为语言错误（与 AV `dispatch_list_index_error` 一致），
无错误边缘的程序保持 trap 70（有测试钉住）。另：错误边缘程序关闭 text 运行时的逐操作 trace
（加法开关 `ac_rt_trace_ops`，默认开），使 `MN-LANG-ERROR` 行成为 stderr 首行；带错误边缘的调度
模块也走调度路由。

**观测通道的修正（T-07，三轮复审）**：§3 第 6 点「exit 70 + 机器可读标记行」不成立——标记行程序可打印；
改用专用退出码 73 后程序又可直接 `return 73`；固定尾行程序同样可打印。通道最终为「exit 73 + stderr
末行 `MN-LANG-EXIT <每请求随机数>`」，随机数由 worker 生成、嵌在本次发射的目标里（调度路由由包装层
在入口前交给运行时）。第三轮复审再指出：随机数因此是程序映像里的明文，带 `platform.mem`/`file`/
`process` 的程序读得到——进程内没有对这类程序保密的值，换交付方式也无解。取舍是**把保证的范围说准
并强制**：嵌入随机数的链接按名拒绝这三类平台能力（语料里没有 ac-direct 行用到它们）。详见规范 §2。

**`D-1163-02` 裁定（T-05）**：五行不是出口码分歧而是原生表示缺陷（生成器/变体状态 code 24、
boxed nil code 30），错误展开够不到；记档保留，owner 为生成器/变体状态表示。
## 4. 其余指令（T-04/T-05）决策

**决策 D-1170-05（closures 车道的容器表示）**：不另造表示——closures 单元直接移植
collections 车道的 List/Variant/Place/Field/Str 指令臂，二者同用 16 字节 cell 与同一
`mn_coll_*` 运行时；容器形参按共享（非 move）传递；`BorrowEnd` 在 closures 车道改为 drop
（与 collections 车道一致，修掉一处实测泄漏：`find` 的模式字面量残留 live 节点）。

**决策 D-1170-06（放宽只对语言路由生效）**：容器/char/`DefKind::Method` 单元的准入由驱动
显式传入的 language 路由标志选择（`units_from_checked_with(…, language)`、
`admit_layouts_with(m, language)`、`emit_unit_coff_language`、`for_closures_unit_with`）。
冻结的 closures tier、增量会话、冷生产者与恢复路径保持 1170 之前的白名单——
「容器捕获以 `mn.unsupported.type` 具名拒绝」的既有断言（K06、typed-container）原样保留。
不用 capabilities 是否为空做启发式：纯 closures+list 模块没有任何 capability。

**决策 D-1170-07（owned Str 字段读）**：语言 profile 下落到 owned `Str` 槽的 `FieldGet`
在通用车道降为 `ac_rt_own_clone`——与 AV 的 `field_get_val`（克隆字段值、根保持所有权）
一致；owned profile（要求 `StrView` 目的地）仍走既有 view 臂。

**决策 D-1170-08（文本指令落点）**：`StrFind`/`StrTrim` 复用 text-runtime 既有
`ac_rt_str_find`/`ac_rt_trim_range`；`StrUpper` 新增 `ac_rt_own_upper`（**全 Unicode**
简单大写映射表，由工具链 `char::to_uppercase` 生成——即 AV 自己的参照；112 万标量全量
比对）；`str.to_lower()` 仍具名拒绝。`ListFieldView` 把 Stateful 车道的臂移植到 collections
车道。顺带修复 `mn_coll_str_slice` 把分配器的合法空片段误判为拒绝。

**决策 D-1170-09（float 打印文案）**：采用 AV 的 console 规则（`fmt_console_f64`：NaN /
Infinity / -Infinity；与整数相差 <1e-9 且 |x|<1e15 打印为整数；否则最短 round-trip 十进制），
原生面以 no_std Dragon4 最短打印实现（整数算术，无浮点指令/libm）；对 Rust `{}` 与 AV
规则各做了百万级随机比对，零不一致。console/1 的「float 文案未定义」边界由此关闭。

**仍具名的边界（T-04/T-05 范围内）**：

| 边界 | 行数 | 理由 |
|---|---|---|
| closures 车道 owned 元素 place | 7 | 放行后读出的 owned 元素无作用域末释放故事（实测 live-node 审计 `live=3`）；需运行时提供非占有 view 帮助函数 |
| `Dyn(List)` 动态下标读写（`ObjectGet`/`ObjectSet`） | 5 | 需要新的 lowering 与运行时帮助函数，属特性而非补丁 |
| `mir.profile-type`（Dyn 仅在 dynamic profile） | 1 | 单元路径缺 `av.language-values/1` capability（lowering 侧） |
| `legacy.14_borrow.*` Dyn 入口 | 9 | `mn.admit.collections-closure: Dyn entry has no i32 descriptor`（观测面，N3 同类） |

## 5. 不做的事

- 不建第二前端；B/E 类交前端面计划与 PLAN-1164。
- 不改 `MirInstr`/`Terminator` 形状；不改 AV/A2R/Gen1 的任何判据或运行时。
- 不为让某行通过而特判语料源；运行时缺口一律具名。
