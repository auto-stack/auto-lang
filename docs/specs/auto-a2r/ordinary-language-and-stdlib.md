# A2R Ordinary Language & Stdlib

> **Status**: experimental
> 路径：`experimental/ace/crates/a2x-rust`（crate `auto-a2x-rust`）+ worker `probe::a2x-worker` | 依据：Design 51/60（PLAN-1115）

普通 Auto 源（`auto.source.language.av/v1`）→ 共享 Checked HIR → `SemanticView` → 统一 language 通道降落 → 真实 rustc → 受控执行。执行闭包不含 AV、旧 VM 或旧 AST emitter。

## 通道 identity（窄通道并列，互不相换）

| 面 | 身份 |
|---|---|
| 运行 recipe | `ac-a2r/hir-language-run-v1` |
| 发射 recipe | `ac-a2r/hir-language-emit-v1` |
| fileset schema | `auto.a2x.rust.language.fileset/1` |
| cert schema | `ace.a2r-hir.language.cert/1` |
| worker profile | `language` |
| 降落入口 | `lower_language_program`（collections 族统一 lane） |
| 固定组 | `case-a2r-language-parity`（target=a2r） |

## 已验域

### 数值/文本/record（AX-A/B 基础+扩面）
- 961 全数值面（i8..f64 字面量、checked 算术、类型转换矩阵含 widening 补对）、text 连接/NUL/char/查找/trim/大小写、record 构造/字段/深克隆、闭包（不可变捕获域）。
- V-01：数值边界（i64 精确/i64::MIN/narrowing）、具名 trap（Overflow/DivByZero/RemByZero）、NUL 文本（4 标量/9 字节/跨 NUL 拼接）、调用副作用序（marks 23 + mark_b→mark_a 序）。

### 动态对象/null（PLAN-964 投影）
- `A2xDyn` 共享值（Rc handle=AV 别名语义）：对象 map（`BTreeMap<A2xKey, A2xDyn>`）、共享列表（`Rc<RefCell<Vec>>`）。
- 身份键（Text/Int/Bool 互异）；运行时分派（map 键查找/列表 i32 索引）。
- 具名陷阱：`ObjectMissing`/`DynType`/`ObjectCycle`（对齐 AV av.dyn.*/av.trap.dyn-type 后缀；反环=插入可达性判定，对象/列表两侧）。
- `NilLit`/`DynCast{test_nil}`/`ObjectCtor/Get/Set`；dyn 相等；owned 文本读=拷贝。

### 模块/全局（981 模式）
- 绑定器全局图（init_order/module_init_fns）→ `static mut` 零值+init 链包装器前置；module.global 访问器→`GlobalRead/GlobalWrite`。标量域。

### 借用/move（A2R 具名拒）
- 普通面整体移动=纯局部绑定（HIR 无 Move 节点）与显式 `.move`（HIR `Move` 节点）→ `List`/`Array`/`StrOwned` 与含拥有资源的记录（`record.resource == true`）在显式 `.move` 时均杀源局部，移后再读或字段写入具名拒 `a2x.unsupported-expr`（含 `use-after-move`，与 AV `mir.use-after-move` 等价）；纯标量记录维持按值复制并在 `entry_language` 拒显式 `.move`（`a2x.ownership-required`）。
- 借用记录参数在生成的 Rust 中是引用。当接收方需要拥有记录时（例如 `Map.set` 插入或替换含 `Str` 的记录），A2R 用记录复制函数构造接收方持有的值。显式移动资源记录后仍拒绝再次读取源绑定。回归见 [p1194 V04](../../../crates/auto-lang-ace-host/tests/p1194_package_stdlib_a2r.rs) 和 [1360 移动对照](../../../crates/a2x-worker/tests/cases/plan1346_dynamic_array_a2r.rs)。
- 整局部赋值（`Assign Local`）在右值求值与旧值 `replace_frees` 判定（已移动局部不释放旧槽）之后复活根局部；分支合并按含早退感知的并集计算（不从已返回分支继承 kill，非返回任一支的未恢复 kill 仍使汇合后读取失效）。
- 借入嵌套行传列表视图参数（`total(a[0])`，`PLAN-1360` 闭合 `D-1346-03`）：`language` 通道在调用点通过单次求值的 `a2x_coll_list_alias` 共享句柄绑定传 `&mut A2xList<E>`，保持原所有者存活/释放，非法下标仍跑期陷阱 `trap:ListIndex`。
- MoveOwn 参数按值传递+消费过滤（wrap 释放+temp 名，`Move` 参数直接识别不二次求值）；View+Variant 调用点克隆（源保活）。

### 错误/捕获（跨帧）
- `fail(msg)` 经帧错误槽（thread-local）跨帧携带消息。
- 受保护区（`Loop.unwind{kind,message}`）内 fallible 包 `WrapIntercept`（LangError+ListIndex+TextIndex→kind=4+取消息+break 至 catch 臂；其他 trap 照旧传播）；未捕获以消息重抛。

### 泛型/编译期/基础库
- 泛型：共享实例化 pass（`instantiate_auto_program`）；spec-methods 实例化后为具体 HIR 函数。
- 编译期：`#{...}` CT 服务 bind 期求值（MemoryEnvelopeSink+prepare_auto_ct），冻结常量入产物。
- 基础库：嫁接 stdlib（972 冻结文件）——`.to(int)` 转换+text-scan 族（find/trim/trim_len/upper）+List 模块，经 language 通道。
- metadata：`#[c, vm, rs]` 目标属性体。

### 降落细节
- 捕获闭包：Capture 参数=body 前置参数（Move=值转移/Borrow=不可变 Copy/str-view）；Shared（var-cell）具名拒。
- List 字段读=独占借用别名（`&mut`）；owned 文段读=克隆（部分移动安全）。
- OwnedClone：List 深拷贝/A2xDyn 深/Str 视图克隆/record 生成助手。
- 通道字节稳定：COLL_CORE 按 trap 枚举切分参数化重建（904 通道冻结字节不变）；语言陷阱+DYN_RT 仅 language 通道附加。

## 语料实跑范围（PLAN-1168，2026-12-01 冻结）

- 选中面：`crates/auto-lang/test/cases/language.suite.ad`（suite `78c26d5e…`，37 文件 /
  625 Case / 2009 check）中 `adapter=probe`、`action=run`、`recipe=ac-a2r/hir-language-run-v1`
  的 **544 行**（PLAN-1168 533 基线 + PLAN-1222 新增 11 行：`14_generators/yield-close.case.ad` 6 行、`16_comptime/evaluation-macros.case.ad` 1 行、`17_async/tasks-actors.case.ad` 4 行），
  全部 `state=RUN`。
- 实测：`cargo t case-a2r-language-parity`（PLAN-1222，Windows x64 MSVC，真实 rustc+link.exe）
  **544 PASS / 296 SKIP / 0 FAIL / 0 ERROR（1200 NOT_RUN），exit 0**；`ace-a2x` **443/443 PASS，exit 0**；`case-av-language-parity` **623 PASS / 296 SKIP / 0 FAIL / 2 ERROR**（仅既有 `py.*` torch infra 超时，零新 AV 回归）。
- 12 条 `D-1168-01..05` 历史差额收口：**11 条已晋升通过** + **1 条并发合同边界**（`av.parity.1090.typed-handle-return`：A2R 使用 OS 线程 `std::thread::spawn`，跨任务打印序 `one\ntwo` 不在 A2R 并发合同内，不以偶发序启用）。D-1145-01/02/03 已闭合
  （`1082.nested-index-place` `value:28`、`1088.filter-order-calls` `value:42`、
  `1092.singleton-task-reuses-mailbox` `value:42`）。
- 行隔离：每行独占 `case_dir`（源、`main.rs`、可执行文件）；`detail` 前缀 `stage=<frontend|
  lowering|compile|link|run|tool>`；`source_sha256`/`oracle_sha256` 见 test-case-inventory。

## 失败阶段与判定（PLAN-1145）

- worker 失败响应追加 `stage` 键：`frontend`（`a2x.source-diagnostic/1` 信封，逐 cause 带 stage/code/message/span）、`lowering`（`a2x.unsupported-expr|op|type`）、`compile`（生成 Rust 的 rustc 错误）、`link`（链接器/工具链）、`run`（程序非零退出）、`tool`（spawn/截止/IO/containment）。
- 父侧判定：`link`/`tool` → `Status::Error`（环境故障，被测程序未执行）；`lowering`/`compile`/`run` → `Status::Fail` 并记 `mismatch{observation:"stage"}` + `detail="stage=<x>: …"`。
- 负例行断言 `stage` + `code`（probe 阶段词汇表为 `parse|resolve|typecheck|verify|backend|link|run`，`backend`/`link` 由 PLAN-1145 追加）；正例行按行自有 oracle（`exit=0` + stdout `value:<n>`/`trap:<Name>`）精确比较。
- 可观察文本：未捕获 `fail`/`.?` 失败以 `trap:LangError` 出现在 stdout；可捕获的下标陷阱在 `catch e` 中得到 `IndexError: index <n> out of range`。

## 观察协议（a2xworker/1）

- stdout：精确一行 `value:<n>`（int 结果）或 `trap:<Name>`（未捕获语言陷阱）；文本结果行为
  `value:<text>`。
- stderr：程序自身的 stderr 与**授权 marks**（`mark_a`/`mark_b` 按执行序；语言车道与
  collections 通道一致）。源含 `hir.test.mark_*` 的行在 stderr oracle 中显式声明 marks。
- 前端拒绝：结构化 `a2x.source-diagnostic/1` 信封（stage/code/span）；负例行断言 `stage`+`code`
  （含 `message-contains`）。
- run 阶段失败：`stage: run` + `code: a2x.program-exit` + `message-contains`（调度/进程级
  abort 的具名原因）；可捕获语言陷阱仍以 stdout 的 `trap:<Name>` 表述。

## 边界

- A2R 具名拒：`use-after-move`、`borrow-escape`（返回帧内局部派生的 `str` 视图）、
  非标量模块全局（`only compute-surface scalar globals …`；标量域为 i8..u64/f32/f64/bool，
  Str/variant/object/closure/List 全局与记录 `module.global.take` 在域外）、C provider
  （`a2x.foreign-kind`，rust-only FFI 域）。
- 生成器跨挂起捕获 List 视图参数（PLAN-1222，SD-01）：language 通道把 `A2xList<E>` 升级为引用计数堆盒 `A2xListBox<E>`（`AtomicUsize` + `free_fn` + `Drop` + `a2x_coll_list_alias`），在调用点、生成器状态机 `A2xvOption*` 克隆与变体构造中保留调用方可见的原地别名修改；显式 `.clone()`（`OwnedClone`）仍经 `a2x_coll_list_clone` 深拷贝，且 `collections_runtime_source` 在 `!language`（PLAN-904 非 language 通道）下保持冻结字节不变。嵌套 `unwind: None` 循环体使用 `RStmt::LabeledLoop`/`LabeledBreak` 与 `WrapInterceptData.label` 继承外层受保护循环标签，确保生成器 `close` 跨嵌套调用的错误准确落入外层 `catch`。
- 调度：std 线程 + 有界通道（协作序不保证）；`await` 的消耗/关闭/未知 future 为具名进程级
  sched fail（`already-consumed`/`closed without replying`），`go` 消耗 deferred。PLAN-1222 闭合 `D-1168-02..04` 适用项：跨线程 `LangError` 经 `SchedValue::LangErr` + `a2x_sched_await_lang`/`a2x_sched_await_any_lang` 恢复进入 `try/catch`；复合 `Variant`/`Record` 消息载荷经 `SchedValue::Any(SendAny)` 跨线程传递；未回复 `ask` 在 `a2x_sched_recv()`/`a2x_sched_stopping()` 立即丢弃 `TASK_REPLY` 触发 `"closed without replying"`。`av.parity.1090.typed-handle-return` 的跨任务打印序 `one\ntwo` 属 OS 线程并发合同之外。
- 退出与背压。收尾先关闭邮箱，等待已启动任务及其派生任务结束，再释放尚未启动的捕获。惰性任务首次启动时一次性移交环境并发布唯一端口。发送和请求在登记锁内取得发送权，在锁外等待容量。关闭后拒绝新发送，已取得发送权的操作可以完成。回归入口为 `scheduler_nested_drain_and_bounded_mailboxes`。
- 异步块拥有文本捕获与生命周期（PLAN-1361，SD-01）：`lower_sched_call_coll` 在 `future_` 分支延后通用实参求值，避免先产生无消费者的 `__cap_str_*` 同步移动副本；`Move` 捕获拥有 `A2xStr` 时按受检捕获表转移一次所有权并将源槽记入 `moved_locals`（正常与错误清理均跳过已移交源槽，借入 `str` 视图经 `a2x_v_lit` 只读装配，外部读后借用由前端 `resolve` 报 `source.closure-use-after-move`，`~{}` 内借用捕获报 `source.closure-capture-unsupported`，标量写保留私有副本）。`sched_future_adapter_<sig>_c<callee>_e<expr>` 经 `a2x_sched_as_str` 只读借出捕获串，体结束后调用 `a2x_sched_free_vec(a)` 并在错误路径释放 `a2x_lang_take_err()`；`a2x_sched_materialize` 拒绝发送失败载荷、`a2x_sched_detach` 与 `a2x_sched_drain` 回收已脱离或未启动 `lazy_futures` 环境与残留 awaiter，保持单次消耗拒绝（`already-consumed future`）及 `collections_runtime_source`（`!language` 通道）不变。
- 包工程与静态分支（PLAN-1222，SD-03）：`ac_a2r_lang.rs` 对 `#in sys` 双臂重复 `use <pkg>.<mod>` 候选做 `BTreeSet` 去重后再推导包名（闭 `D-1168-05` `1091.assembly-namespace-package`）；标量模块全局域外边界保持不变（`list-global` 不纳入）。
- dyn 深相等（列表逐元素/跨对象）只做标量/ptr；dyn→typed List 恢复、record/variant 进 dyn=具名拒。
- 多变体臂 is-链（守卫臂回落再投影）：同一 scrutinee 被多次投影时先深克隆再 take（PLAN-1145 F6），
  已支持。
- 文本语义：owned 文本读=拷贝；`legacy.14_borrow.017` 的 AV `mir.mut-conflict`（视图被 move
  失效）在 A2R 不适用（D-1145-04 类语义差异）。
- 包工程：多文件/包走 a2x-store 冷路径（`ac_a2r_lang.rs` 已支持 `#in sys` 去重包推导）；store 会话面（a2x-store Family 路由）归 1116 工程交付。

## Spark AArch64 原生发射、编译与执行证据要求（PLAN-1383 SD-02）

- **真实编译链与产物核验**：在 `aarch64-unknown-linux-gnu` 上，`a2x-worker` 通过 `run-language` 发射 `auto.a2x.rust.language.fileset/1`（`main.rs`、`a2x_runtime.rs`、`generated.rs`）并调用本机 `rustc` 产生可执行的 ELF64 `AArch64`（`e_machine=183`，即使磁盘测试文件名沿用 `.exe` 后缀，亦须经 ELF 头核验，不得仅凭文件名或 `generated.rs` 签收）。
- **Linux 构建隔离**：`crates/a2x-worker/src/crun.rs` 的 MSVC `cl.exe` 查找与 `crates/a2x-worker/tests/conformance.rs` 的 `plan1248_c_provider`（Windows C-DLL）以 `#[cfg(windows)]` 隔离，保留 Windows 原 C 通道合同不变，非 Windows 返回显式 `CToolError`。
- **原生固定入口与子集边界**：`cargo test --locked -p ace-a2x-worker --test conformance lang_a2r_1115::`（15/15）与 [spark_parity_1383.rs](../../../crates/a2x-worker/tests/spark_parity_1383.rs) 注册于显式固定组 `cargo t ace-spark-a2r`（`all = false`，`tools = ["case-parent", "a2x"]`）；仅声明已覆盖样本（`1078`、`1085`、`1365`、`1090`、`1370` 与 `1115`），总语料分母 `a2r=669 RUN` 中的其余行待后续按需扩面。缺失或错架构 `a2x-worker` 必须显式报错，禁止回退到 AV。

### Web 后端模块中的列表与标量（PLAN-1410）

`crates/a2x-rust/src/web_lib.rs` 生成 Web 后端模块及伴随库。已知类型的
`List<T>.get(i)` 返回元素值，非复制类型保留独立所有权。对列表变量的
`set(i, v)` 写入原列表，按槽位下标访问，越界沿用 Rust Index 的失败语义。
文本列表存储为 `Vec<String>`。按值传参后还会读写该列表时保留调用者的值。
块内重名变量只在其词法作用域内遮蔽全局。

普通全局变量读取及全局列表的 get、len、clone 先取得自有值再释放锁。
本通道的全局列表 push、set 在写锁前求实参，允许用同一列表的元素更新另一槽位。
受支持的数值等标量可用 str 转为文本。非核心 `auto.<module>` 的具名原生导入
沿现有整模块规则解析到 `crate::<module>`，模块和 Cargo 依赖由消费工程提供。
以上规则限此 Web 模块生成器，不扩展 HIR 语言通道或其他方法的支持范围。

### Web 后端应用内建解析、适配器与遮蔽（PLAN-1413）

- `.to_str()` 与 `.str()` 同义，用于受支持标量转文本。
- `File` / `file` 接收者仅在未遮蔽（非局部、非全局、非具名导入项）时降落为
  宿主 `fs` 适配器（`read_text`、`write_text`、`create_dir`、`is_dir`、`size`）；
  同名局部或导入仍保留原语义。
- 2 参 `http.post(url, body)` 降落为 `auto_host_runtime::a2r_std::http::post_response`
  （返回 `Response`，保留既有 3 参 `async fn post` 与 `fn post_sync`）。
- `json.has_key` 经 `AdapterRule::BoolToIntIf` 与 `JsonValue.has_key` 引用证明收口；
  `json.{type_of,stringify,get,get_at,len,keys}` 的字符串输入走对应 `*_str` 助手。
- `guess_expr_type` 为 `fs`、`File`、`Env`、`str.uuid`、`json`、`http`、`Response`
  调用提供对应返回类型，保持错元数拒收与实参单次求值。
