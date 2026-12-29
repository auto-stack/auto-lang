# auto-ac 组件可加载模块（ac.mod/1）

> Status: active（2026-11-29 PLAN-1097 T-02 交付，Design 63 阶段 1；2026-12-01 PLAN-1172 增补 §10
> 宿主服务声明与绑定入口）。AutoUI/`node` 组件程序
> 的 AC 机器模块形态：产物、导出表、回执、状态模式与拒绝面。宿主侧装载后的派发/实例/代际
> 不在本文件（PLAN-1161）。本文只记录已实现并有回归绑定的事实；§9 列明未交项。

## 1. 目标与边界

同一份 Node 源的业务与绑定由 AC 机器码执行：组件源 → 共享前门 → MIR → 机器函数 + 导出表，
宿主进程内装载后按事件调用导出入口。**不新造语义**：值面、cell 表、handler 集与文本叶都是
AV 车道执行的同一套共享 lowering 产物，差别只在产品形状（机器码 + 导出表，而非 ABC + 解释器）。

不做：JIT；改 MIR/ABC 指令集；`Str`/record 类型 model 字段的原生状态 cell（标量车道边界——
**根模式车道已交，见 [native-instance-state.md](native-instance-state.md)**）；
跨 ABI 传 `iced::Element`、Rust trait/闭包或 `String` 借用布局；Linux 腿。

## 2. 产物

| 产物 | 内容 |
|---|---|
| `<stem>.acmod.dll` | 每个入口一个函数导出 + 每个文本叶一个 thunk 导出（§3a）+ 每个标量 cell 一个数据导出；只导入 `KERNEL32.dll`/`BCRYPT.dll`，无延迟加载导入、无转发导出；无进程入口、无导入库 |
| `<stem>.acmod.json` | 回执，即模块身份（§4） |

入口顺序固定：`init`、`seed`、每个 `on` 分支的 handler（按源声明序）、每个文本叶。
符号沿既有私名空间：函数 `ac8.<owner-axis>.<def_id>`，cell `acg.<owner-axis>.<ordinal>`。
输出目录只含这两个文件。`stem` 取自源文件名：同一输出目录里同名源指同一产品，后一次构建整体
替换前一次。

## 3. 构建管线

1. `acmod::build` 先执行源大小上限（`config::MAX_INPUT_BYTES`，与 exe 车道同一常量）。
2. `compile_component_event_program_allow_stateless`（同一前门与唯一 verify 的 AC 专用准入：**无 `model` 字段的静态组件也受理**；strict 入口 `compile_component_event_program` 行为不变，AV 侧仍以 `component-shape` 拒它并走静态面）产 `checked`、各 `def_id`、`cell_names`。
   legacy `widget` 头按调用方给的别名读：产品入口默认 `Accept`（与生产宿主 `ace_native`、
   `ace_package_lane`、A2R bridge 一致），`--node-alias reject` 只认规范 `node`。
3. 以 `init` 为根一次 lowering；`init` 引用每个 cell，整个事件程序闭包落在同一 module。
   `verify_mir`。
4. cell 表（无标量载体即指名字段拒绝）→ `admit_program_startup`（零参 `I32` initializer、
   无 `GlobalTake`）。
5. `split_units` → 每单元 `emit_program_unit_coff`；另加一个**独立数据对象**
   （`emit_program_data_coff`，`Linkage::Export` 的 cell 定义）供单元导入、供导出表交出地址。
6. `link_dll`：`/DLL /NOENTRY /NOIMPLIB`，逐个 `/EXPORT:<symbol>`；每次调用私有暂存目录
   `.link-<pid>-<进程内序号>`、暂存对象名带 pid。崩溃进程遗留的暂存目录不在此回收。
   **同一进程内一次只发布一对**（进程级锁）；不同进程对同一 stem 的并发构建**不串行化**，
   其备份与回滚可能交错——结果只可能是缺回执或指纹不符，装载器都拒，但不会得到错误放行。文本能力模块链入已落地的 `ac.runtime.text.v1` 运行时库
   （调用方给的支持库原样链入；未给而模块需要时自动定位）。
7. **发布前自校验**：模块先链到暂存目录，回执按暂存模块字节生成，随后按装载器的同一套规则
   （`parse_receipt` + `verify`）核对；不通过的产物**不发布**。通过后先改名回执、再改名模块——
   两次改名之间目录里是"新回执 + 旧模块"，装载器按指纹拒，绝不会出现"旧回执 + 新模块"。
   任一步失败都先尝试回到原状（`acmod_publish::publish_pair`）：模块改名失败时（Windows 上目标
   模块仍被别的进程映射是现实情形）撤回新回执、放回旧回执，**上一对产物保持完整**，命令以
   `publish` 错误退出并注明。若回到原状本身失败（新回执撤不掉，或旧回执放不回），错误信息
   **指明残留物与旧回执的位置**，构建保留该旧回执（不删暂存目录）；此时目录可能不可用，
   装载器按指纹拒。

### 3a. 文本叶的宿主可调 thunk

文本叶返回 `Str`——私 ABI 下的 `(ptr, len)` 两个机器返回值，宿主无法按稳定的 C 帧调用，
且指针只在 guest 释放前有效。构建因此给每个文本叶再导出一个链入模块的 cranelift 小函数
（`acmod_thunk`）：`acmod.text.<ordinal>.v1`，帧为 `(out: i64, cap: i32) -> i32`。

- 文本装得下（`len <= cap`）：拷贝 `len` 字节到 `out`，返回 `len`（空文本返回 0）；
- 装不下：返回 `-len`，宿主以更大缓冲重试。

thunk 只搬运文本叶的结果，不含组件语义；拷贝后它调用 `ac_rt_own_free` 释放 guest 的 `Str`
（文本叶为它分配，thunk 是唯一持有者）。guest 取不到文本时（运行时以空指针加负数码报告），
thunk 返回 `i32::MIN + code`、不拷贝、不释放。回执 `entries[]` 中
`kind: "text"` 的行带 `"thunk": "<符号>"`，其它种类为 `null`；装载器要求文本叶必须有
thunk、其它种类不得有，并把 thunk 计入导出集的相等比较。这关闭了 Design 63 的 Q-63-03。

调用约定 `WindowsFastcall`（x64 Windows ABI）。入口的机器帧由回执 `params`/`result` 给出
（`cranelift_sig_of` 的私 ABI 载体：`i32`/`i64` 字；`Str` 为 `(ptr, len)` 一对，record 为一个
地址）。最小计数器：handler `() -> i32`，`init () -> i32`，`seed (i32) -> i32`，文本叶 `() -> Str`。

## 4. 回执（`ac.mod/1`）

| 键 | 含义 |
|---|---|
| `abi` | `ac.mod/1`；其它值在解析期即 `acmod.module.mismatch` |
| `backend` / `mir_profile` / `hir_profile` / `owner_axis` | 身份轴 |
| `source_sha256` | 源字节 SHA-256 |
| `text_lib_blake3` | 链入的文本运行时库身份（不链时为 `null`） |
| `capabilities` | 模块获准的能力族 |
| `module` | `{path, sha256, state_mode}`；`sha256` 是模块字节 SHA-256 |
| `cells[]` | `{name, type, symbol, width}`，与源 `model` 声明同序同名；`width` ∈ {4, 8} |
| `entries[]` | `{ordinal, kind, def_id, symbol, msg, payload[], params[], result[], thunk}`；`kind` ∈ `init`/`seed`/`handler`/`text`；`ordinal` 为 0..n 按序 |
| `entry` / `modules[]` | **仅包构建**（PLAN-1166）：入口 `package::module` 与有序 `{key, source_sha256}` 单元身份；单源回执不含这两个键 |

`params`/`result` 只携带机器字名（`i32`/`i64`）。`params` 是**信息性**的：装载器不按它执行
arity／类型检查，调用前核对帧是宿主派发面的职责（PLAN-1161）。

**回执即身份**：宿主只按回执装载与派发，不按名字猜导出。回执未签名——导入审计的可信度以回执
本身的可信度为上限。

## 5. 装载期校验（`acmod_load`）

解析回执时检查**装载与派发所依赖的键**：`abi`；`module.sha256`（64 位十六进制）与
`module.state_mode`（必须是 `module`）；`entries` 非空且每行的 `ordinal`（0..n 按序）、`kind`、
`def_id`、`symbol`、`msg`（字符串或 null）、`payload[]`、`params[]`、`result[]` 齐全且类型正确
（`params`/`result` 只收 `i32`/`i64`）；`cells[]` 每行的 `name`、`type`、`symbol`、`width`（4 或 8）；
无符号被命名两次。任一不符即 `acmod.module.mismatch`。**不校验**的键：`backend`、`mir_profile`、
`hir_profile`、`owner_axis`、`source_sha256`、`text_lib_blake3`、`capabilities`、`units`、
`module.path`——它们是身份信息，装载器不据此做决定；入口 `kind` 的先后顺序与 handler 必带
`msg` 也未强制。

装载前对模块字节依次核对，任一不符即具名拒，**不装载、不调用**：

| 核对 | 不符时 |
|---|---|
| 模块字节 SHA-256 == `module.sha256` | `acmod.module.mismatch` |
| PE 导出表 == 入口符号 ∪ cell 符号（缺、多都拒，报具名符号） | `acmod.module.mismatch` |
| 地址表任一槽位的地址落回导出目录内（转发器，不论是否有名字指向它）；导出目录大小为 0 或装不下自身的头与表（会缩小转发器判定窗口） | `acmod.module.mismatch` |
| 导入 DLL 与延迟加载 DLL ⊆ `{KERNEL32.dll, BCRYPT.dll}`；VA 型延迟加载表不支持 | `acmod.module.import` / `acmod.module.mismatch` |
| 装载后每个回执符号可 `GetProcAddress` | `acmod.module.mismatch`（已装载的库随句柄释放） |

PE 镜像按**不可信输入**读：段数上限、表长按"必须落在实际字节内"先行核定，畸形/截断/噪声
镜像只会得到具名拒绝，不会越界读或按伪造计数分配内存。

装载用 `LoadLibraryExW(DLL_LOAD_DIR | SYSTEM32)`——只搜模块自身目录与 System32，不搜 CWD。
`LoadedModule` 记下装载时所依据的回执符号集；`symbol()` 对集合之外的名字一律拒绝。`symbol()`
返回的 `Symbol<'_>` 借用模块本身，`Drop`（即 `FreeLibrary`）后无法再持有；取裸地址是 `unsafe`
操作，由调用方保证不在借用期之后使用。

已知限制：校验对**磁盘上的字节**做哈希，装载却按路径映射；若同一路径此前已被映射，
`LoadLibraryExW` 返回既有模块而不管磁盘现状。宿主须保证一个路径只对应一次构建。

## 6. 状态模式与实例隔离

`state.mode: module`（当前唯一模式）：标量 cell 是模块自身的可写数据。实测事实：

- **同一路径只映射一份模块**——对该路径的两次装载拿到同一 cell 地址、共享状态。
- **实例隔离靠每实例一份模块文件**（不同路径 → 不同映射 → 各自 cell）。

因此宿主后端必须为每个实例使用独立的模块副本路径；`cells[].symbol` 的地址按模块实例解析。
Design 63 的"状态根作首参"（B1）未实现：它要求闭包内所有函数改签名以透传状态指针，超出本次
"只接产品通道"的范围。需要单文件多实例时另行立项。

## 7. 构建期拒绝

| 情形 | 诊断 |
|---|---|
| 源超过输入上限 | `input-size` |
| model 字段无标量载体（`str` 等） | `acmod.state.unsupported-carrier`（指名字段与类型） |
| 入口不在 lowering 闭包内 / 无签名 | `component-entry` |
| cell 不在 lowered globals | `component-cell` |
| 组件前门诊断（含非组件源、`--node-alias reject` 下的 `widget` 头、strict 入口才拒的 `component-shape`） | `component-frontdoor`（带原诊断） |
| initializer 非零参 `I32`、出现 `GlobalTake` | `global-initializer` / `global-take`（沿 `admit_program_startup`） |
| 空导出集 | `module-exports` |
| 发布前自校验不通过 | 不发布，原样返回 §5 的拒绝 |

被拒的构建不留任何产物；发布失败的构建保留上一对完整产物。

## 8. 回归绑定

`crates/native/tests/acmod_loadable_module.rs`（`cargo t ace-native`；需准备的
`ACE_TEXT_RUNTIME_LIB`，测试与 CLI 子进程都显式使用它、不触发其编译）：

| 用例 | 判据 |
|---|---|
| `acmod_counter_module_receipt_matches_pe_exports` | 回执与 PE 导出表逐符号一致；8 个导出（init/seed/3 handler/文本叶/文本 thunk/cell）以**源**为独立 oracle；导入在白名单内、无延迟加载；输出目录只有两件产物 |
| `acmod_machine_counter_trajectory_and_two_instance_isolation` | 真调用机器 handler，读回 `0→1→0→0`；两副本 `(1, 2)` 互不串 |
| `acmod_same_path_maps_one_module_and_shares_state` | 钉住 §6 的边界事实（不是隔离的 PASS） |
| `acmod_negative_controls_reject_before_any_call` | 删导出、多导出（在装载边界拒并具名）、改指纹、截断、异 ABI、不可解析入口、回执外符号各自具名拒 |
| `acmod_incomplete_receipts_are_a_named_rejection` | 缺键、乱序 ordinal、错 kind、非机器字载体、错宽度、短指纹、异状态模式、重复符号 |
| `acmod_pe_reader_treats_the_image_as_untrusted` | 伪造计数/段数/头偏移、空、零、噪声、每个前缀长度（短于最后一个导出名串的前缀**逐个**必须被拒）、头部逐位翻转：只得到具名拒绝或一致读出 |
| `acmod_forwarded_export_is_refused_with_a_matching_fingerprint` | 指纹吻合的转发器导出仍被拒 |
| `acmod_build_rejections_name_their_subject_and_leave_no_product` | 指名字段拒绝与输入上限，均无产物 |
| `acmod_rebuild_over_a_mapped_module_keeps_one_consistent_pair` | 在模块被映射时重建：成功则新产物对自洽；失败则上一对原样保留且仍可装载、无残留 |
| `acmod_publish_real_file_system_happy_path` | 真实文件系统上有／无旧对两种情形都整对落地、目录无残留（`tests/acmod_publish.rs`） |
| `acmod_publish_single_failures_leave_one_whole_pair` | 内存文件系统上每个单点失败（旧回执移不开／新回执就位失败／模块替换失败，各有无旧对两情形）：回到旧对或空目录，不留文件 |
| `acmod_publish_failed_recovery_names_what_is_left_and_keeps_the_previous_receipt` | 新回执撤不掉、旧回执放不回：错误指明残留与旧回执位置并保留它 |
| `acmod_text_thunk_copies_the_leaf_text_into_a_host_buffer` | 真调机器 thunk：容量恰为 7／64 时得 `Counter` 与长度 7，容量 6／0 时得 `-7` |
| `acmod_global_cells_stay_outside_the_numeric_lane` | Numeric 车道保持原拒绝，同单元 `Program` 车道放行 |
| `ac_native_build_module_publishes_a_loadable_module` | CLI 只发两件产物且可装载；非组件源与 `--node-alias reject` 退出非零；默认接受 legacy `widget` 头 |

## 9. 未交与后续

相对 Design 63 / 原 PLAN-1160 合同，以下**未实现**：

- 导出名沿既有 `ac8.`/`acg.` 符号；无 `acmod.call.<ordinal>.v1`、`acmod.ping.v1`、
  `acmod.state.size.v1`。
- 回执无 `state {size, align, cells[].offset}`（cell 以导出符号交出地址）、无 `desugar_hash`、
  `per_unit_sha256`、`manifest_fp`、`linker`、显式 `arity`。
- 无 `acmod.state.invalid` / `acmod.state.released` / `acmod.call.rejected`：装载器不执行
  ordinal／arity／类型核对，"释放后调用被拒"由宿主的生命周期保证，不在模块层。
- 导出表不区分函数导出与数据导出；校验是对两个集合的相等比较。
- 文本叶返回值出口已以 thunk（§3a）交付，thunk 释放 guest 的 `Str`（运行时轨迹逐次
  `LIT id=n`／`FREE id=n`）；分配失败路径（`i32::MIN + code`）只有代码，无用例。
- **ABI 说明**：`ac.mod/1` 未升版，但文本叶的 `thunk` 现为必填——由已落主的编译器切片首版
  （无 thunk）产出的回执会被装载器以 `acmod.module.mismatch` 拒；模块需用当前编译器重建。
- 带 `msg` 载荷的 handler：**标量（≤3 个 `i32` 字）已在宿主侧接通并按回执 `params` 校形**；
  `Str` 载荷（借用 ptr+len 的所有权规则）仍被宿主具名拒，无机器读回用例。
- 多 cell、`f32`/`f64`/`double` 字段已有构建期覆盖与**宿主读回用例**（PLAN-1166：载体重宽定族、
  源拼写定值；真实 003 页 `F64(0.0)/F64(32.0)`）。
- 组件源里的 `use`（包导入）不在组件道能力集内；AV 走的是包车道的源准备。AC 侧的包接线
  未做。
- 宿主侧派发面、实例生命周期、ui980 效果面：PLAN-1161。

## 10. 宿主服务声明与绑定入口（`ac.mod/1` 加法，PLAN-1172）

模块代码触面宿主态服务（HTTP、编辑器、文件）时，回执与导出各加法扩展；**不触面的模块回执结构不变**
（不新增字段、不新增导出，既有装载方按缺席处理），其行为不变。模块**字节**不作判等承诺：构建不可按摘要复现，且文本运行时的改动
（回滚补释放、`ac_rt_epoch_poison`）会链接进每个模块。无宿主服务的模块保持原有导入——根列表的替换仍走
`mn_coll_drop`（同一不带宿主服务的列表源，模块在 master 与本计划下同为 55808 字节）。`ac.mod/1`、
`ac.state/1` 均不升版。

| 项 | 契约 |
|---|---|
| `host` | `{"bind_entry": "acmod.host.bind.v1", "table_abi": "ac.host.table/1", "suspend_status": 1}` |
| `host_services[]` | 代码实际调用的服务，按**目录序**（即服务 id 升序）：`{symbol, sig, capability, suspend}`；`sig` 取自下表目录（一处声明）；`capability` 取自模块的宿主导入声明，通常不带版本后缀（`http.client`），导入声明缺席时回退为目录能力的带版本形式 |
| 导出 | `acmod.host.bind.v1`，帧 `(state, table: i64) -> i32`；进导出名录，受装载期导出集精确匹配约束 |
| 解析 | `acmod_load::parse_receipt`：`host` 与 `host_services` 必须同在或同缺；符号必须是目录项且不重复；`bind_entry` 进符号集 |
| 表 | `HostTable { abi=1, count=27, ctx: i64, call: extern "system" fn(ctx, service: u32, seq: u32, *mut HostFrame) -> i32 }`，宿主分配、宿主所有 |
| 帧 | `HostFrame { argc: u32, status: i32, args: [HostArg; 4], out: HostArg }`，`HostArg { kind: u32, a: u64, b: u64 }`：`kind` 1 借用文本 `(ptr,len)`、2 `i64`、3 `f64`、4 `bool`、0 空。`out` 的借用文本在 `call` 返回前有效，模块立即拷成 owned |

目录（`native/src/acmod_host.rs::SERVICES`，**服务 id 即目录下标**，两侧同一来源）：

| 族 | 符号 | 签名 | 能力 | 可挂起 |
|---|---|---|---|---|
| HTTP | `auto.http.{get,delete}.v1` | `(str)->str` | `http.client` | 是 |
| | `auto.http.get-json.v1` | `(str)->json`（模块对结果文本 `mn_json_parse`） | `http.client` | 是 |
| | `auto.http.{post,put,patch}[-json].v1` | `(str,str)->str` | `http.client` | 是 |
| 编辑器 | `auto.widget.editor.cursor-line.v1`、`cursor-col.v1`、`selection-len.v1`、`fold-hidden-count.v1` | `(str)->i32` | `widget.editor` | 否 |
| | `auto.widget.editor.text.v1` | `(str)->str` | `widget.editor` | 否 |
| | `auto.widget.editor.set-text.v1` | `(str,str)->bool` | `widget.editor` | 否 |
| | `auto.widget.editor.{undo,redo,select-all,cut,copy,paste}.v1` | `(str)->bool` | `widget.editor` | 否 |
| | `auto.widget.editor.fold-toggle.v1` | `(str,i32)->bool` | `widget.editor` | 否 |
| 文件 | `auto.widget.file.exists.v1`、`read-text.v1`、`write-text.v1` | `(str)->bool`／`(str)->str`／`(str,str)->unit` | `widget.host` | 否 |
| | `auto.widget.fs.join.v1`、`fs.tree.v1` | `(str,str)->str`／`(str,i32)->str` | `widget.host` | 否 |

目录每项另记 `effect`：该调用有**外部副作用**（全部 HTTP、`file.write-text`、会改动编辑器的编辑器服务）。
`HttpCall`（`back.api` 客户端体内的挂起点）与上表的 `PlatformCall` 在 Stateful 车道落为同一类宿主调用点；
同步取值与显式 `await`（AGE 的 `.wait` 是解析器层类型改写，不发 MIR）在机器层无差别。

### 10.1 构建期具名拒绝（新增）

| 码 | 条件 |
|---|---|
| `ac.host.suspend-in-init`／`ac.host.suspend-in-seed`／`ac.host.suspend-in-text-leaf` | 根初始化入口、seed、文本叶可到达挂起点（它们没有重放路径；`.Init ->` 是普通消息 handler，可挂起） |
| `ac.host.shape` | 目录声明的结果形状与调用的 MIR 签名不一致（两侧行将漂移） |
| `ac.host.frame` | 实参数超过 4，或目录项的参数个数与调用不符 |


## 11. Windows x64 离线发行试点（LOCAL-LANG-CALC-AC）

`ac-native build-package <目录> --entry <包名::入口模块> --version <版本> --release --output <目录>`
读取平级的 Auto 模块。显式传入 `--support-lib` 指定发行文本库，按需再指定进程内集合库。
`--theme` 提供已导出主题的声明文件，`--overlay` 接收构建工具生成的根组件导入、状态、消息和事件补充。
两项均属于构建输入。源文件不回写。只将匹配的已声明主题导入交给渲染端。
当前兼容层在内存中处理旧式字符串返回值、可变局部所有权和简单局部之间的复制。
它仅覆盖已验证的写法。通用类型推导和任意跨包依赖解析仍受前端支持范围约束。

发行回执保留原始模块标识和 SHA-256。另以 `build` 记录 release、x86_64-pc-windows-msvc、
Cranelift speed、版本、预处理模块和依赖摘要，区分原始输入与实际代码生成输入。
生成器将 speed 限于当前包构建，失败退出也要恢复。短路循环每次到达条件都要重算左值，
仅在需要时计算右值，包括从 continue 返回的情况。不得将产生条件值的语句提升到循环外。

使用存储能力的根组件在已有 ac.mod/1 和 ac.state/1 基础上，额外声明
`storage_exports` 数组，依次为 `ac_rt_storage_get` 与 `ac_rt_storage_set`。
加载器核对构建配置、根状态、声明和实际导出。模块只维护进程内表。持久化归宿主，
须在 Init 前恢复、成功处理消息后按变化写回。此入口交付原生模块与回执，Windows
窗口、资源及单文件 EXE 组装由 AutoUI 负责。旧入口和既有无存储模块仍可用。

回归绑定见 `crates/native/src/acmod/release.rs` 的测试、
`crates/core/tests/cases/plan981_age_package_modules.rs` 和本地计划记录的 Win64 正负控。

## 12. Windows x64 静态应用目标（LOCAL-LANG-CALC-STATIC）

在第 11 节包入口同时传入 `--release --static`，用
`ace-collections-runtime/static-host` 构建进程内支持库。
默认的动态产物和现有加载器仍按原有合同工作。静态模式只产生 AMD64 COFF
对象、宿主兼容归档与 `app.acstatic.json`，不调用 DLL 链接器。
发行代码开启内联栈探测，跨页分配必须触及中间页，宿主无需预先提交整个保留栈。

`ac.static/1` 保留原始输入及预处理摘要、模块、字段和调用帧信息。
`link` 包含 `coff-x86_64` 格式、相对路径顺序表和逐输入 SHA-256。
清单是提交点。写入失败不能让旧清单指向被覆盖的对象。
宿主在最终链接之前核对受信任回执、构建身份、路径、哈希和入口签名，
将对象及静态支持库交给 MSVC。禁止混入自带冲突 CRT 定义的独立运行库。

静态根状态沿用 ac.state/1 原有布局，在尾部增加变化位图。公共字段按回执
`cells` 顺序编号，低位在先。成功提交后累计可能变化的字段，回滚不会
错误提交更新。标量对照快照，字符串替换保守标记，不能解引用旧指针。
可原地变化的容器允许保守标记。以 `state.dirty_bytes` 为容量调用
`acmod.state.dirty.v1(root,out,cap)`。完整读出后清零，失败不消耗标记。
读取和清除由同一根状态的唯一所有者串行执行。

有存储能力时同时提供 `ac_rt_storage_version`，成功写入可推进版本，
即使新旧值相同。版本号不是变化键列表，失败写入不能触发同步。
静态桌面宿主以根状态的稳定地址区分实例。同一映像可以同时持有多个活动根。
按回执核对 `context_exports`。初始化之前先用 `ac_rt_context_enter(root)`
取得租约，在同一线程内完成受管键载入、初始化或消息和相关读操作，随后调用
`ac_rt_context_leave(root)`。各根独立维护存储表、存储版本、分配账本和集合。
执行期间串行切换上下文，不允许线程内嵌套进入，不能在租约内等待其他根回调。
释放前重新进入该根，先释放状态再调用 `ac_rt_context_drop(root)` 销毁上下文并退出。
不得再次 leave 或在清理成功前复用地址。跨根读写及错误所有者释放必须报错。
同一持久化文件的外部并发写入仍需应用层协调。

### 原生 Store 互操作

`ac-store-bridge` 接收单独的 `ac.store/1` 计划，把每个处理器中的有序操作
编译为 Windows x64 COFF。每次调用只借用同步帧，宿主导入校验消息并操作对应的
类型化根。非零结果终止本次操作序列。不得将它计作完整的 `ac.static/1` 应用。
其 Store、后端及子组件的实现归原生宿主。保留在宿主的处理器须显式列出。

### 静态根的编辑器服务

按收据声明的版本绑定宿主。纯文本运行库导出 `ac_rt_text_context_*` 三个操作，
带集合的运行库导出 `ac_rt_context_*` 三个操作。只要初始化或处理器使用 JSON
或集合，即使公开状态只有标量，生成与链接也应选用带集合的同一运行库。

`ac.host.table/8` 保持旧服务编号，49 至 63 是编辑器操作。普通帧为 128 字节。
编号 60 使用 296 字节扩展帧，后七个参数位于原返回槽之后。字符串按 UTF-8
借用，整数按 32 位位型传递，布尔只允许 0 或 1。表 9 追加文件打开与保存，
编号 64、65。具体签名以 `crates/native/src/acmod_host.rs` 的服务目录为准。
编辑器和对话框调用同步返回，未导入的服务不得由宿主隐式开放。

表 10 将编号 66 至 103 用于文档、编辑操作、插件、滚动、系统最近文档和帧计时。
保留此前表的全部编号。编号 75、88 分别借用扩展帧的第 5、6 个参数或第 5 个参数。
宿主必须先验证导入、表版本和参数个数，再访问额外参数。浮点坐标以种类 6 的低
32 位传递 IEEE 754 单精度位型，帧时间以种类 2 的 64 位整数返回，未使用的填充为零。
对未支持的服务，静态包应在发射前集中报告，不产生部分成功的安装包。

由组件状态生成的初始化参数过多时，编译器分段生成内部辅助函数。用户声明的函数签名
仍受原参数数目约束。事件把普通局部列表值赋给同类型模型槽时，模型取得独立所有权，
允许之后读取局部列表。显式移动后读取仍是错误。扩大源码构建的校验工作量上限不改变
载入外部模块时的解码限制。

本地从源码编译的静态 AGE 函数对槽、基本块和指令三张表分别设 65,536 项上限，
合计不超过 131,072 项。所有权校验预测整图快照超限时可按强连通分量处理，
保留仍有后继读取的状态，含异常边。分量内部仍需迭代至不动点，分析内存不得超过
256 MiB。此策略不改变外部输入的解码或验证限额。

静态根的构造器和用户声明的 Init 处理器分别验证。合成字段读取器复用已校验的
初始化定义，不得重新执行用户初始化。打印等可观察操作不得因结果未使用而省略，
未能编译的消息应明确记录并阻止完整程序生成。

原生状态函数具有多个返回点时，I32、Bool 和 Char 可按同一传输类型共用成功
出口。先把标量作为块参数传入，按原顺序释放本帧拥有的资源，再写入成功状态及
返回值。传出所有权的结果仍须从释放集合中排除。失败、挂起和异常分支各自保持
原有状态与回滚语义。
