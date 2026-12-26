# auto-abi / resource-and-callback-bridge

> **Status**: candidate（`autoabi.win-x64-v0.1-candidate` 资源扩展，PLAN-939 r3 delivered）
> 路径：`experimental/ace/crates/abi`（worker/cside/resource_provider/worker_source）+
> `crates/auto-lang-core`（父判定）+ `crates/auto-test-case`（契约）

有限 foreign 资源、句柄与同步回调桥的已交付现状合同：在 937 中立契约与
938 受检 source 调用之上，把 buffer view、record const/mut/out、opaque
handle 与同步 per-call callback 接到双真实消费者（native/A2C）。资源分析
唯一权威在 core verifier；后端只消费中立投影，不复制 ownership 推导。

## 支持矩阵（方向 × 形态）

| 公开形态 | NI/CI（source import） | CE（source export） | TP（typed peer） |
|---|---|---|---|
| BufViewBytes/Utf8 | 支持（`t939_byte_length/scalar_count` 族）；NUL 为数据、len=字节 | 支持（`ExportLane::ViewText`：公共 `(data,len)` 对→`a2x_str_view`） | S07 字节/Utf8 |
| record const/mut/out | 支持（纯 record 闭包=自然对齐标量、指针 view/out；mut 排他、shadow/commit） | mut 支持（公共闭包指针+回写；const 需 `view` 参数语法=冻结面边界） | S07 RecMix |
| opaque Handle | 支持（provider 代际/唯一 destroy/声明式 clone hook；owned 移动/lease） | 不承诺（typed peer 另证） | S07 |
| multiout/BufOut | 支持（事务：全部准备→成功一次 commit；失败 caller 字节逐字节不变，半树原方回收） | — | S05 原列表 |
| CallbackFn+ctx | 支持（同步 per-call、callback-by-name 静态 trampoline、错误 latch 非成功哨兵、noescape 可观测） | 不承诺（typed peer 另证） | S07 宽回调 |
| i64/u64/f64/char 宽形态 | source 域具名拒（D-960-1 词表） | 同左 | 仅 TP（S07） |

- 声明侧 mode/layout/clone/deleter 的**逐轴**失效案例需新受审 provider
  manifest（机制由 provider 代际轴与 digest 键精确失效佐证；
  见 KNOWN-DEBT D-939-AX-1）。
- certify 路径的 str/record **导出函数**签名事实仍属 934 冻结词表
  （`produce_fn_sig` PortableTy={Unit,I32,Bool}）；扩展= D-960-1 关闭条件
  （KNOWN-DEBT D-939-CE-1 certify 臂）。

## 唯一资源事实与凭证计划

- core 在受检 signature/effect 上产出**唯一** per-call 凭证计划
  （`ForeignCallCredential`：view borrow 携派生 owner、exclusive Mut/Out
  车道+sig atomic 承诺、handles_in+provider tag、owned_out 凭证、
  callback 具名目标、ctx symbol）；`ForeignResourcePlan` 由声明+调用点计算，
  经 CheckedModule/CheckedFunction/SemanticView 双路携带。
- a2x lower_rt **严格消费**：资源 foreign 调用缺凭证行=响亮拒；后端不
  重推导 ownership（详见
  [auto-a2x/checked-resource-facts.md](../auto-a2x/checked-resource-facts.md)）。

## 失败原子性与生命周期

- mut/out 事务：shadow/snapshot 先行，成功与值域验证后一次 commit；失败
  保持 caller 字节与 provider 半树由原方回收（t939_txn/txn3+全分配域
  fault sweep 佐证）。外部 IO 副作用不承诺回滚。
- provider 代际：静态绑定、binding generation 单调递增；真 lease 钉住在用
  旧代，末次释放后 GC 真回收；错 provider/旧代/伪造句柄受控拒。
- **对象确定性**：C 编译旗标含 `-Brepro`（COFF TimeDateStamp 归零）——
  provider 对象 digest 是绑定身份，GC 回收 chunk 后的重编译必须复现同
  digest（否则 restore 身份断裂、会话砖化；实测无 -Brepro 时同源两编译
  12 字节漂移）。

## 认证与预算

- recipe `abi/resource-foreign-certify-v1`；deck `abi.resource-import-deck/1`
  /manifest `ace.foreign.manual/2`（resource 函数经 FnFact 可选 `resource`
  字段携带 `autoabi.contract.resource-sig/1`，None 时 wire/digest 不变）；
  report `abi.resource-import-report/1`；逐 deck 受审 reference oracle。
- 超限取消：typed `foreign.resource` 拒（reserve-before-allocation）、接受
  根保留、清理在配额耗尽下完成；预算恢复后同编辑正常发布。
- 恢复：缺 required 会话页=typed `foreign.restore.*` 拒（provider 为可复产
  工具产物、确定性重编译；**不暗冷启动**）；伪 pointer decode 拒且不覆写。
- 正式采样：资源 lane 六场景×30（fresh/warm-hit/body-edit 硬门/
  provider-transition/callback-warm/recovery-edit），五暖门 P90≤2000ms
  实测 776–1025ms；原 797 六场景继续同 crate 绿。

<a id="linux-ports"></a>

## GNU Linux 的通用回调与完成端口

AV 在 AAPCS64 和 SysV AMD64 上沿用下文的租约和完成协议。Spark 验证 AAPCS64，SysV 的实机验收归 OS-102。动态 provider 的签名、装载和镜像寿命见[准入合同](linux-dynamic-scalar-provider.md)。

- 通用回调最多 12 个物理字。整数、指针及视图的地址和长度依次使用 8 个 ARM 或 6 个 x64 通用寄存器，浮点独立使用 8 个寄存器。一个签名最多溢出一个寄存器组。userdata 入口按前序通用字数定位 token，再核签名和代际。整数及浮点返回各取本组的首寄存器。
- 同步回调限当前线程的有效调用帧。跨线程执行须有可存储授权及可发送闭包快照。会话关闭撤销租约，已进入的调用持有快照至返回。带 userdata 的旧 token 无法调用新闭包。无 userdata 的池仍为 64 槽，地址复用后没有代际信息，提供方必须在撤销和重用前停止调用，不能以此地址标识永久订阅。
- AV 的异步提交在显式参数后附加完成函数、64 位标识和取消字节地址。非零返回表示未受理，不能再访问标志或回调。受理后即便取消也须完成，第一次完成是最后一次可访问标志的边界。取消标志须按原子字节读取。迟到和重复完成不能再次发布结果。调用方超时和后台代码退出是两件事。
- collections-runtime 的 GNU 端口以 pthread 互斥量保护 256 槽。条件变量使用 CLOCK_MONOTONIC，同次等待复用绝对截止。负数无限等待，零立即检查。已完成优先于后来的取消，wait 返回 0 并写状态和值。超时或取消返回 -2147483641，置取消字节，保留槽至迟到完成。拒绝提交走 abort_submit 直接归还。重复和旧代完成累计 late_dropped_count，不写入新代。初始化失败或满表时 open 返回 0。
- 使用 POSIX 端口的最终宿主须提供 pthread 和单调时钟。直接 AC 仍有独立目标与链接门，匹配的 SysV 发射器可产生带端口符号的对象，回调、异步或按值声明与目标不符时报 foreign.target。ARM 零 CRT 静态路线未提供外部归档和 pthread 链接。端口能力不扩展语言层的 CancelScope、有限等待或可用目标。

## PLAN-1373 回调租约实测边界（2026-12-17）

在既有 937/1309 合同上复验 AV 宿主侧通用回调，不改变 ABI、不放宽权限、不扩展进程外承诺。

- **授权**：`ResKind::GeneralCallback` 的 `CallbackMode::Storable` 仍需
  `STORABLE_CALLBACK_CAP`；缺授权在编译期拒绝，不调用 provider、不发布租约。
  `CallbackMode::Sync` 仍只在本次 foreign 调用/回调帧有效，调用返回后撤销，
  不因具备可存储能力而默认跨线程或跨执行持有。
- **租约身份**：每次注册分配包含 slot 与 generation 的 token。撤销 A 只使 A
  失效；旧 A token 不得撤销、命中或消费后来复用同一 slot 的 B。代际推进回收
  该会话旧租约、闭包快照及无 userdata trampoline 池槽；旧代回调在入口
  fail-closed，并按返回类型给出失败哨兵（i32 为 `i32::MIN`）。槽仅在
  `in_flight == 0` 时复用，在途调用由独立快照持有到返回结算。
- **可存储执行**：跨线程执行使用注册时的 `SendClosureSnapshot`。同一线程在后续
  VM 执行中遇到旧 closure 环境已失效时，回退到该已注册快照；原活帧闭包环境
  仍有效时保留原 live 路径。撤销或代际后的 token 在入口先被拒绝，不执行闭包体。
- **失败与回收**：无效回调签名在发布 slot/token 前拒绝，不留下活动租约；无
  userdata 的池槽在撤销或代际推进后释放为可用容量。安全对照只通过 token、
  登记表或存活回调表断言失配，不重复解引用已消费的原始指针。
- **证据入口**：`crates/av-core/src/callback_bridge.rs` 的注册表单测覆盖
  撤销 A→重注册 B 的旧 token 对照、回调体计数、代际回收 64 个池槽、失败不发布；
  `ffi_3a_general_callback_1309::v01..v05` 覆盖 AV/C、AV/Rust、AC PE 与旧式回调；
  `crates/abi/tests/cases/avrs_stdlib_1114.rs` 与
  `crates/abi/tests/cases/stdlib_autodown_ffi_1293.rs` 从原 Auto 源替换读数，
  固定 `hi=1` 的 `lo` 位型（0、1、2147483647、-2147483648、-1），保留真实
  provider、`clock_close` 和后继逻辑，并拒绝 `(0,0)` 与负高字。

## PLAN-1374 异步完成、取消与迟到回收边界（2026-12-18）

在 Win64 x64 上按受控 provider 屏障复验 1310/1311 的完成、取消、超时与迟到
回收。等待者结束和外部最后一次访问是两件事，不能用一个 `Released` 事件代替
全部资源回收。

- **AV（`ForeignSession::execute` → `foreign_exec::call_dynamic` async 分支）**：
  `register_async_wait` 同时分配登记 ID、`CompletionPorts` port 与 waiter。提交
  返回 0 后，宿主 `CancelFlag`/墙钟唤醒等待方时会设置 `waiter.cancel_flag` 并
  调用 `ports.cancel(port)`；事件流立即记录 `Cancelled`、`Released`，但
  `ASYNC_WAIT_REGISTRY` 条目、waiter 与 cancel flag 仍由登记表持有，直到外部调用
  `async_done_trampoline`。trampoline 先取出登记 ID，再用 `ports.complete` 对迟到
  值记录 `LateDropped`；不写结果、不唤醒已经离开的等待方。trampoline 是最后一次
  外部访问，完成端口记录终态后回收该 port 记录，避免长生命周期会话中的已释放
  tombstone 无限累积。宿主调用未成功返回或 provider
  明确拒绝提交（非零）时，调用方用 `reject_async_submit` 统一撤销登记、取消并
  回收普通端口。返回零且导出 panic 标志时，调用方报告失败，仍须按已受理
  保留取消标志到最后一次回调。提供方未受理时必须返回非零，受理后必须完成
  回调。未完成的登记继续计入容量上限，不能把取消误作外部访问终止。
- **AC 直接 PE（`ace-native` 生成 `ace_async_port_*` + `collections-runtime` Win64
  SRWLOCK/CV，256 槽）**：`ace_async_port_cancel`/`wait` 超时把槽置 `CANCELLED`、
  置 cancel flag；`wait(..., 15ms)` 返回 `-2147483641`。槽在外部迟到
  `ace_async_port_complete` 到达前保持占用，迟到回调使槽回到 `FREE` 并增加
  `late_dropped`。`abort_submit` 只用于未受理提交，立即置 `FREE`；旧 generation
  的 `ctx` 不能完成复用后的新请求。`complete` 先发布时，后续 `cancel` 不覆盖成功。
- **A2R/A2C 一次性原始上下文**：A2R 生成桥的 `done_cb` 对 `Arc<State>` 原始强引用
  消费一次；A2C 生成桥使用调用栈上的 `a2x_async_slot`。两者只在已受理后调用一次
  完成通知；对同一原始上下文再次解引用不是合同允许的故障注入，重复完成测试只
  通过安全的 token/登记表/受控 trampoline 做。提交非零时 A2R 丢弃未移交原始引用、
  A2C `ace_foreign_fail` 终止；受理后非零完成在提交写回前走宿主失败/陷阱，不成为
  语言级业务 `catch`。
- **C 声明侧**：`form=fallible ret=i32 errors=... async=true` 的 ABI 没有同步
  `int32_t* out` 参数（终态由完成回调携带）；头文件只声明显式参数，C importer
  不再错误地要求它带同步 out 指针。非 async 的 fallible 声明仍必须保留原末尾
  out 参数；带 `structured_error` 的 async 声明仍按 L-05 单独处理，本项不放宽。
- **保留差距（L-06）**：直接 AC 生成路径固定 `timeout_ms = -1`，没有从语言入口调用
  `ace_async_port_cancel`/有限超时；A2R 生成桥等待 `Condvar::wait`（无超时）且不
  读取传入的 `cancel_flag`；A2C 生成桥等待
  `SleepConditionVariableSRW(..., 0xFFFFFFFFu, 0)` 且不读取 cancel flag。底层 AC
  端口支持有限超时/取消不等同于语言入口已接线；新增 `CancelScope`/select/超时
  承诺仍须设计裁定。

## 历史与证据

- 计划过程与逐 finding 证据：`docs/plans/archive/`（PLAN-939 归档件，
  §9 rounds 1-22）。
- 独立复审：r3 冻结提交 `c9f60314f` needs_fix→修复 `ea3eb327c` final
  pass（AC-01..08）。
- PLAN-1373 work/review 记录见当前计划 §9；该计划只补 AV 宿主存量租约
  的回收/快照回退及 FFI 时钟测试前提，不改变公开 ABI。

<a id="plan-1476-nonscalar-global-ownership"></a>
## PLAN-1476 Rust 进程内非标量全局所有权、回滚与末次释放（2026-12-26）

在 Spark Linux ARM64 上针对同步进程内 Rust→Auto 派发（`auto-host-runtime::inprocess_contract` + `auto-lang-ace-host::inprocess_service`）确立非标量全局值（首验 `Str`）的生命周期、失败回滚与关停释放合同，并复用 PLAN-1338 适用反例：

- **借用、复制与转移三态分离**：
  - 只读借用视图（`ScopedStrView` + `BorrowViewToken`）仅在有效调用回调期内可读且指向 AV `StrArena` 真实地址；调用期结束后自动失效，再次访问或伪造/越界令牌具名拒绝（`inprocess.view-{expired,invalid,oob}`），不得解引用过期视图。
  - `CopyDetached` 按 `DispatchBudget` 字节上限复制出脱离源地址的独立结果；`TransferOwned` 交付持有真实 AV `StrArena` 句柄的 `OwnedServiceStr`，在源字符串释放、实例替换及宿主关停（`shutdown()`）后仍可读，直至外部持有者执行末次 `Drop` 时精确释放一次（`allocs == frees && live == 0`）。
  - 实测经受检 Auto 模块完成 `""`（0B）→ `"A中😀\0"`（9B：`41 e4 b8 ad f0 9f 98 80 00`）→ 覆盖写入，并与独立 Rust 值逐字节一致。
- **候选取样与七类 1338 注入负控原子回滚**：每次派发通过 `ProgramSnapshot::preview_global_update` 在候选副本中求值并预检结果快照，仅在撤权与代次复核通过后执行不可失败的 `prepared.commit()`。逐项注入字节预算差一字节（`8 < 9`）、AV/宿主分配失败、非法 UTF-8/无效视图、回调重入、可捕获 panic（不跨 ABI 展开）、执行中撤权及关停后迟到/换代旧票，均在预期阶段拒绝且不污染已提交全局状态与已签发只读持有；恢复授权或重开后可立即恢复正常派发。
- **优雅关停与 W4 零残留**：`shutdown()` 先阻断新派发、待在途租约退出后按持有关系释放实例；关停前取得的只读 `OwnedServiceStr` 存活至末次释放且不可再派发。W4 同源 30 轮（60 次进程内派发、5 次回滚、2 次实例替换、10 次转移、10 次复制、20 次释放、0 次外部进程启动）结束后，活实例、在途租约、活动视图、拥有字节与 AV `StrArena` 活缓冲全部归零。跨线程回调租约与异步取消归 PLAN-1480。

<a id="plan-1474-spark-bulk-bindings"></a>
## PLAN-1474 Spark ARM64 批量数据生成适配、失败写回与 Panic 隔离（2026-12-26）

在 Spark Linux ARM64（`aarch64-unknown-linux-gnu` / AAPCS64）上针对同源 Rust provider 的公开方法与具体类型实例（`impl BatchConfig`）确立同步批量数据传输、失败原子回滚与 panic 隔离合同：

- **确定性生成适配与零派发准入**：经 `auto-bindgen::rust_auto_import::import_rust_auto_for_crate`（`allow_unsafe = false`）从公开方法与具体类型生成显式 shim 与声明，两次独立生成在 `shim.rs`、`manual.json`、`manifest.json`、`report.json` 上逐字节一致；未知/不安全形态（泛型、`unsafe fn`、裸指针、元组返回）具名跳过，禁止手改生成物或静默放宽能力。换库（`foreign.artifact`）、旧声明（`foreign.prepared`）与缺能力（`source.foreign-capability`）均在 AV、Direct AC、A2R 三端派发前拒绝，provider 调用计数恒为 `0`，合法恢复后立即重开可用。
- **三端批量视图、边界校验与原子回滚**：`ManualManifest::validate` 与 `linux_scalar::Frame::pack` 开放 `ResourceSig::is_aapcs64_sync_bulk_or_resource()`（`ViewText`/`ViewBytes`/`TypedSlice`/`OutBytes`/`OwnedStr`/`OwnedBytes`/`CEnum`/`TypedHandle`/`RecPtr`/`StructuredReturn::{ResultI32, Option}`）。三端与直接 Rust 在 `"A中😀\0"`（9B）、空值、`[0x00, 0xFF, 0x7A, 0x00]`、有序 `BatchRecord` 切片（3 元素单批仅发起 **1 次**业务调用）与枚举上输出完全一致。`CEnum` 未知判别值（`foreign.enum`）、非法 UTF-8（`foreign.utf8`）及 `> 1 MiB` `TypedSlice`（AV `foreign.call-bytes` / A2R `AutoTrap::Foreign(-2147483646)`，0 次派发）均在派发前拒绝。可写切片 `[3, 5, 8]` 采用私有副本暂存，仅完整成功时一次写回 `[4, 6, 9]`；先写后返 `Err(-7)`、非法 UTF-8 返回或可捕获 panic 时严格保留 `[3, 5, 8]`，后续合法调用正常提交。
- **Panic 隔离分层诚实边界**：`panic=unwind` 在生成 shim 内通过 `catch_unwind` + `f0_panic_flag()` 捕获，不跨 ABI 展开且不提交局部写回（AV 报 `foreign.panic`、A2R 经 `a2x_take_rust_panic_flag()` 返 `AutoTrap::Foreign(-2147483642)`）；`panic=abort` 绝不宣称进程内捕获（`caught_in_process: false`），由隔离运行子进程终态（`SIGABRT`, `-6`）与干净重开实证恢复。

<a id="plan-1479-arm64-zero-crt-async-port"></a>
## PLAN-1479 ARM64 零 CRT 异步完成端口与等待原语（2026-12-26）

在 Spark Linux ARM64 零 CRT 静态产物中，`crates/collections-runtime/src/async_port.rs` 在 `all(target_os = "linux", target_arch = "aarch64", feature = "arm64-zero-crt-async", not(feature = "in-process"))` 下选用 `async_port/linux_arm64.rs`（默认开启，宿主 `in-process` / `--no-default-features` / x86-64 与 AV `linux_async` 继续完整保留 `async_port/posix.rs`）：

- **零 libc 同步与单调截止**：以三态 futex 互斥量（`LOCK` 0/1/2）与单调条件序号（`COND_SEQ`，在持锁期间快照并在状态发布后持锁递增与 `FUTEX_WAKE_PRIVATE`，消除丢失唤醒）及 `CLOCK_MONOTONIC` + `FUTEX_WAIT_BITSET_PRIVATE` 单一绝对截止实现（`EINTR` 唤醒重查且不延长截止），零 `pthread_*`/libc 符号导入。
- **保留 256 槽与原 ABI 合同**：沿用全部 9 个 `ace_async_port_*` 符号及返回码约定（负数无限等、零轮询、正数毫秒；超时或取消返回 `-2147483641` 并置原子取消字节，槽保持到首次外部完成再归还；拒绝提交走 `abort_submit` 立即归还；已完成优先于取消；旧代或重复完成计入 `late_dropped_count` 且绝不覆盖复用的新槽 `44`）。
- **静态实链与原语限制**：受控提交后延迟经零 CRT 原生 `SYS_CLONE` 线程在同一静态 ELF 内实测等待者挂起（`observed_parked=1`, `free_while_pending=255`）→ 完成 `999` → 进程内 `free_after_direct=256`、`free_final=256`。依赖 `pthread` 的提供方保持宿主/AV 路径，不引入动态依赖。Auto 语言级有限等待/取消与 `D-1405-01` 裁定留 PLAN-1480。

<a id="plan-1480-callback-leases-and-cancel-scope"></a>
## PLAN-1480 语言级 `CancelScope` 有限等待、回调租约与三态收口（2026-12-26）

在 Spark Linux ARM64 上不引入新语法、不改动共享 `MirInstr`、`PLATFORM_SOURCE_OPS`（157/157 冻结）或 `Cargo.lock`，将 `stdlib/ace/asm/cancel.at` 的 `CancelScope` 单调截止与取消传播接入直接 AC、AV 与 A2R，并加固 AV 通用回调租约注册表：

- **Auto 语言级截止与取消传播（Direct AC + AV + A2R）**：
  - `stdlib/ace/asm/cancel.at` 修正 `deadline_remaining_ms` 大期限 `i32` 溢出截断（钳位 `2_000_000_000` ms，绝不截为负值/无限等），提供标量桥接原语（`async_scope_enter`/`exit`/`cancel`/`last_status`、`scope_enter_async`），绝不向外部暴露可变 Auto `List` 指针。父子作用域取更早截止、兄弟作用域隔离、提交前已取消（`-18`）或已过期/零期限（`-11`）时外部调用次数恒为 `0`；未入作用域的既有调用保持 `timeout_ms = -1` 兼容。
  - **直接 AC（`crates/native/src/lower.rs` + `collections-runtime/src/async_port.rs`）**：64 槽不透明代次受检等待表在零 CRT ARM64 上经裸 `SYS_CLOCK_GETTIME` + futex 传播有限毫秒与独立线程在途取消；`ace_async_port_cancel_flag_ptr`（含越界保护）与 `ace_async_port_abort_submit` 均接受 `PENDING | CANCELLED` 状态，消除提交前并发取消导致的空取消指针与拒绝提交槽位泄漏。保留底层端口 `-2147483641` 返回码，在服务层区分超时（`-11`）与取消（`-18`）；槽保持到首次外部迟到完成后归还 `256`，已完成优先于取消，重复完成仅发布一次，旧 A（`999`）绝不覆盖复用新槽 B（`44`）。
  - **AV（`crates/av-core/src/foreign_exec.rs` + `av.rs`）**：`AsyncScopeTable` 经 `dispatch_dynamic_with_muts_bounded` 与 `async_done_trampoline` 对齐三类互斥终态（完成先赢 / 取消或超时先赢 / 拒绝提交先赢）。
  - **A2R（`crates/a2x-rust/src/foreign_bridge.rs`）**：`a2x_async_bridge` 改用代次索引 `BTreeMap<u64, SlotEntry>` 单次取回（消除 `Arc::from_raw` 双消费/UAF）、`Condvar::wait_timeout` 单调截止与在 `w.result.lock()` 下同步的 `scope_cancel` 通知（消除 `DEADLINE_NONE` `-1` 丢失唤醒挂死）。
- **回调租约与 64 槽无 userdata 池加固（`crates/av-core/src/callback_bridge.rs`）**：登记/撤销/换代核对来源、能力（`STORABLE_CALLBACK_CAP` + `SendClosureSnapshot`）、会话与有效代次，拒绝已关闭/旧代登记与跨会话撤销；重入调用绝不持有 `REGISTRY` 锁跨越外部代码；无 userdata 64 槽池通过 `pool_in_flight` + `InFlightGuard` 阻断在途调用期间的槽位复用直至提供方返回；常驻镜像计数（`resident_background_image_count`）与每会话/每次租约（`active_leases`/`in_flight_calls`）分账归零。未授权 `CompileTimeEval` 或切换会话均在派发前拒绝且外部回调计数为 `0`。
- **债务裁定**：经独立复审（`0c1a11c8fb`）按直接 AC 同版零 CRT 静态实链全量核验，正式核准关闭 `D-1405-01`；`L-04`（A2R/A2C `GeneralCallback`）与 `L-06` 剩余面（A2C 与多异步 `select`/调度器）独立保持登记，不随 `D-1405-01` 一并关闭。
