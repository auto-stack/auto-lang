# auto-ac 组件可加载模块（ac.mod/1）

> Status: active（2026-11-29 PLAN-1097 T-02 交付，Design 63 阶段 1）。AutoUI/`node` 组件程序
> 的 AC 机器模块形态：产物、导出表、回执、状态模式与拒绝面。宿主侧装载后的派发/实例/代际
> 不在本文件（PLAN-1161）。本文只记录已实现并有回归绑定的事实。

## 1. 目标与边界

同一份 Node 源的业务与绑定由 AC 机器码执行：组件源 → 共享前门 → MIR → 机器函数 + 导出表，
宿主进程内装载后按事件调用导出入口。**不新造语义**：值面、cell 表、handler 集与文本叶都是
AV 车道执行的同一套共享 lowering 产物，差别只在产品形状（机器码 + 导出表，而非 ABC + 解释器）。

不做：JIT；改 MIR/ABC 指令集；`Str`/record 类型 model 字段的原生状态 cell（标量车道边界）；
跨 ABI 传 `iced::Element`、Rust trait/闭包或 `String` 借用布局；Linux 腿。

## 2. 产物

| 产物 | 内容 |
|---|---|
| `<stem>.acmod.dll` | 每个入口一个函数导出 + 每个标量 cell 一个数据导出；只导入 `KERNEL32.dll`/`BCRYPT.dll`；无进程入口、无导入库 |
| `<stem>.acmod.json` | 回执，即模块身份（§4） |

入口顺序固定：`init`、`seed`、每个 `on` 分支的 handler（按源声明序）、每个文本叶。
符号沿既有私名空间：函数 `ac8.<owner-axis>.<def_id>`，cell `acg.<owner-axis>.<ordinal>`。
输出目录只含这两个文件。

## 3. 构建管线

1. `compile_component_event_program`（唯一 verify）产 `checked`、各 `def_id`、`cell_names`。
2. 以 `init` 为根一次 lowering（`lower_checked_{auto_language,owned}_with_init`）；`init` 引用
   每个 cell，整个事件程序闭包落在同一 module。`verify_mir`。
3. `admit_program_startup`（标量载体、零参 `I32` initializer、无 `GlobalTake`）。
4. `split_units` → 每单元 `emit_program_unit_coff`；另加一个**独立数据对象**
   （`emit_program_data_coff`，`Linkage::Export` 的 cell 定义）供单元导入、供导出表交出地址。
5. `link_dll`：`/DLL /NOENTRY /NOIMPLIB`，逐个 `/EXPORT:<symbol>`；文本能力模块链入已落地的
   `ac.runtime.text.v1` 运行时库（与 exe 车道同一分裂：调用方给的支持库为覆盖，否则自动定位）。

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
| `cells[]` | `{name, type, symbol, width}`，与源 `model` 声明同序同名 |
| `entries[]` | `{ordinal, kind, def_id, symbol, msg, payload[], params[], result[]}`；`kind` ∈ `init`/`seed`/`handler`/`text` |

**回执即身份**：宿主只按回执装载与派发，不按名字猜导出。

## 5. 装载期校验（`acmod_load`）

装载前对模块字节依次核对，任一不符即具名拒，**不装载、不调用**：

| 核对 | 不符时 |
|---|---|
| `abi == ac.mod/1`、回执键齐全 | `acmod.module.mismatch` |
| 模块字节 SHA-256 == `module.sha256` | `acmod.module.mismatch` |
| PE 导出表 == 入口符号 ∪ cell 符号（缺、多都拒，报具名符号） | `acmod.module.mismatch` |
| 导入 DLL ⊆ `{KERNEL32.dll, BCRYPT.dll}` | `acmod.module.import` |
| 装载后每个回执符号可 `GetProcAddress` | `acmod.module.mismatch`（已装载的库随句柄释放） |

装载用 `LoadLibraryExW(DLL_LOAD_DIR | SYSTEM32)`——只搜模块自身目录与 System32，不搜
CWD。`LoadedModule` 只出借其回执具名符号的地址；`Drop` 即 `FreeLibrary`，没有悬空入口。

## 6. 状态模式与实例隔离

`state.mode: module`（当前唯一模式）：标量 cell 是模块自身的可写数据。实测事实：

- **同一路径只映射一份模块**——对该路径的两次装载拿到同一 cell 地址、共享状态。
- **实例隔离靠每实例一份模块文件**（不同路径 → 不同映射 → 各自 cell）。

因此宿主后端必须为每个实例使用独立的模块副本路径；`cells[].symbol` 的地址按模块实例解析。
Design 63 的"状态根作首参"（B1）未实现：它要求闭包内所有函数改签名以透传状态指针，
超出本次"只接产品通道"的范围。需要单文件多实例时另行立项。

## 7. 构建期拒绝

| 情形 | 诊断 |
|---|---|
| model 字段无标量载体（`str` 等） | `acmod.state.unsupported-carrier`（指名字段与类型） |
| 入口不在 lowering 闭包内 / 无签名 | `component-entry` |
| cell 不在 lowered globals | `component-cell` |
| 组件前门诊断（含非组件源） | `component-frontdoor`（带原诊断） |
| initializer 非零参 `I32`、出现 `GlobalTake` | `global-initializer` / `global-take`（沿 `admit_program_startup`） |
| 空导出集 | `module-exports` |

非组件源（如 `fn main`）走 `component-frontdoor`，退出码 1，不产出任何文件。

## 8. 回归绑定

`crates/native/tests/acmod_loadable_module.rs`（`cargo t ace-native`；需准备的
`ACE_TEXT_RUNTIME_LIB`，测试内不触发其编译）：

| 用例 | 判据 |
|---|---|
| `acmod_counter_module_receipt_matches_pe_exports` | 回执与 PE 导出表逐符号一致；7 个导出（init/seed/3 handler/文本叶/cell）以**源**为独立 oracle；导入在白名单内 |
| `acmod_machine_counter_trajectory_and_two_instance_isolation` | 真调用机器 handler，读回 `0→1→0→0`；两副本 `(1, 2)` 互不串 |
| `acmod_same_path_maps_one_module_and_shares_state` | 钉住 §6 的边界事实（不是隔离的 PASS） |
| `acmod_negative_controls_reject_before_any_call` | 删导出、多导出、改指纹、截断、异 ABI、不可解析名各自具名拒 |
| `acmod_non_scalar_model_field_is_a_named_build_rejection` | 指名字段拒绝，无产物 |
| `acmod_global_cells_stay_outside_the_numeric_lane` | Numeric 车道保持原拒绝，同单元 `Program` 车道放行 |
| `ac_native_build_module_publishes_a_loadable_module` | CLI 只发两件产物且可装载；非组件源退出非零 |

## 9. 未交与后续

- 文本叶返回值出口（`Str` 的 `(ptr, len)` 跨导出边界、宿主何时促升/复制）未在机器侧调用验证
  （Design 63 Q-63-03）。
- 带 `msg` 载荷的 handler、多 cell、`f32`/`f64` 字段只有构建期覆盖，无机器读回用例。
- 宿主侧派发面、实例生命周期、ui980 效果面：PLAN-1161。
