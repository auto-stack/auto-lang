# ACE FFI 语言能力差距审计（2026-12-08）

> **状态**：`closed (base + P0/P3a)` · 基线审计 G-01 ～ G-10（`PLAN-1303`～`1310`）及 Post-FFI-3B 优先加固项（`PLAN-1311`、`PLAN-1312`）已全部闭环；长远优化留档见 **§5**（暂缓立项）
> **关联文档**：
> - [auto-abi 现状总览](project.md)
> - [Design 41：统一接口元数据、Foreign Interface IR 与跨 ABI 架构](../../design/41-interface-metadata-and-foreign-abi.md)
> - [ACE FFI 能力补全路线图](../../design/strategy/ace-ffi-completion-roadmap.md)
> - [ACE / Native 标准库自研与 FFI 边界审计](../stdlib/design/ace-native-vs-ffi-audit.md)

---

## 1. 审计结论总览

在 `PLAN-1301`（`sqlite` / `tls` 收口）与 `PLAN-1302`（`AV/C` 与 `AV/Rust` 核心 L1 实用化）完成后，标准库层面的多句柄、批量块读写与错误哨兵已补齐；但从**语言与 ABI 设施本身**来看，`use.c` / `use.rs` 仍停留在早期 **F0 阶段的固定调用形态枚举**上：

- **实际源码声明可调用形状极窄**：仅支持固定几种 `(str)` / `(str, i32)` / `(str, i32, i32)` / `OutBytes` / 单一 `(ctx, item)->i32` 同步回调，返回类型仅限 `i32` / `bool` / `Opaque`。
- **上层被迫出现“结构性绕路”**：多参数必须手工拼接进单字符串（如 `"src\ndst"`、`"1:val"`）；读取字符串或二进制载荷无法直接返回 `str` / `Bytes`，只能写入 Provider 静态/句柄缓冲后逐字节 `read_byte(idx)` 取回；64 位时间戳被迫拆为 `hi`/`lo` 两个 `i32`。
- **原因不在底层概念缺失，而在分发面与导入器未贯通**：`foreign-contract` 中虽已预留部分概念原型（如 `OutBytes`、`OwnedHandle`、`CompletionPorts`、`LaneKind`），但 `ForeignCallable` 硬编码枚举、`c_import.rs` / `rust_import.rs` 注释解析器及源码类型检查/lowering 并未放开通用多参数与所有权值返回。

---

## 2. 已验证现状基线（代码实盘）

| 组件 | 代码位置 | 当前实际能力与冻结边界 |
|---|---|---|
| **AV 动态调用分发器** | `experimental/ace/crates/av-core/src/foreign_exec.rs` | `ForeignCallable` 仅枚举 12 个固定函数指针形态（`PureI32`、`PureBool`、`FallibleOutI32`、`ViewI32I32ToI32`、`ViewI32ToI32`、`ViewI32ToBool`、`ViewI32FallibleI32`、`ViewOutBytesToI32`、`OutBytesToI32`、`Owned`、`Callback`、`Completion`）；`callback_trampoline`（L157–209）绑定 `thread_local! SYNC_CALLBACK`，仅支持唯一签名 `fn(i64, i64)->i64`（截断为 `i32`）的同步同线程不可重入回调 |
| **AV `use.rs`/`use.c` 绑定层** | `experimental/ace/crates/av/src/foreign_source.rs` | `bind_*` 按参数个数（`scalars == 0 / 1 / 2`）与 `view_first` 硬匹配上述 `ForeignCallable` 变体，无通用多参数栈/寄存器帧 marshalling |
| **公开标量通道 (`LaneKind`)** | `experimental/ace/crates/foreign-contract/src/lane.rs` | 仅定义 `{i32, u32, i64, u64, f64, bool, char}`；明确拒绝 `f32` 与 `void` |
| **源码资源投影 (`ResKind`)** | `experimental/ace/crates/foreign-contract/src/resource.rs` | 源码声明仅允许 `I32`/`Bool`/`ViewText`/`OutBytes`/`Rec{fields: I32\|Bool}`/`Handle`/`Callback`；显式禁止 `i64`/`u64`/`f64`/`f32`/`List`/`Variant` 与按值返回结构体 |
| **C 头文件导入器 (`auto-bindgen`)** | `crates/auto-bindgen/src/c_import.rs` | `CRet` 仅 `I32 \| Bool \| Opaque(String)`；`CParam` 无宽标量（`i64/u64/f64/f32`）、无切片、无按值/返回 struct；要求头文件手写 `// auto-ffi-c fn ...` 注释（预处理前解析） |
| **Rust 导入器 (`auto-bindgen`)** | `crates/auto-bindgen/src/rust_import.rs` | `RustFnForm` 仅 `PureI32 \| PureBool \| FallibleI32`；要求源码手写 `//! auto-ffi provider` 与 `// auto-ffi fn ...` 注释 |
| **标准库验证样例** | `stdlib/ace/avc/*.{at,c.at}`、`stdlib/ace/avrs/*.{at,rs.at}` | 证明 C/Rust Provider 可靠性，但也反向暴露出缺少 `(str, str)`、缺少直接返回 `str`/`Bytes`、缺少 `i64`/`u64` 等全部痛点 |

---

## 3. FFI 语言能力十大缺口清单（按优先级分层）

### P0：核心语言级阻塞（直接影响任何 C/Rust 库的自然调用）

| # | 缺口项 | 当前限制（源码事实） | 缺失的影响 | 目标形态 |
|---|---|---|---|---|
| **G-01** | **通用多参数 ABI 与动态/原生分发**（`PLAN-1303` 已完成 `FFI-1A`） | 保留 12 个遗留变体兼容；`PLAN-1303` 新增 `ForeignCallable::Dynamic(DynamicCallable)` 与 `dispatch_dynamic`，取消 `use.rs` 4 参数与单 `&str` 限制，开放 `0..=16` 参数 / `<=16` ABI 槽位通用分发（含双 `str`、栈溢出多参、多 `ViewText`） | ~~多参数/双字符串无法直接声明~~ → **已打通**：`AV/C`、`AV/Rust` 与 `AC` Cranelift 原生 PE 一致通过 | 基于通用签名描述符的动态 trampoline（AV）与 Cranelift 直接降级（AC），支持任意参数数量与顺序 |
| **G-02** | **直接返回拥有权 `str` / 原始二进制 `Bytes`（含入参 `&[u8]`）**（`PLAN-1305` 已完成 `FFI-1C`） | 保留旧 `ViewText`/`OutBytes` 兼容；`PLAN-1305` 建立 `AceOwnedBuf` 零泄漏所有权传输、`ResKind::ViewBytes`（`List<u8>`/`&[u8]`/`const ace_byte_t*, uint64_t`）及 `ResOut::{OwnedStr, OwnedBytes}`（纯/fallible，含宿主 `foreign.utf8` 校验与 fail/reject 自动触发 `drop`），打通 `AV/C`、`AV/Rust`、`AC` Cranelift 原生 PE 与 `avc`/`avrs` dogfooding | ~~读文件/TCP/进程/SQLite 文本列与二进制载荷受限于逐字节泵~~ → **已打通**：含 `0x00`/非 UTF-8 原始字节载荷完整往返，双侧 `g_allocs == g_drops` 零泄漏 | 统一的跨界拥有权返回协议（宿主分配/托管销毁），支持直接返回与零额外编码传入 `str` / `Bytes` |
| **G-03** | **完整标量类型矩阵（`i64`/`u64`/`u32`/`f32`/`f64`/`char`/`void`）**（`PLAN-1304` 已完成 `FFI-1B`） | `LaneKind`（937）保持冻结；`ResourceSig::wide_scalars`、`PhysLane::F32`、`PhysRet::Xmm0F32`、`ResKind`/`ResOut`、`auto-bindgen` (`c_import`/`rust_import`)、`av-core` Win64 位置传参/`-0.0`/`foreign.char` 检查与 `native` Cranelift 直调全线贯通 | ~~64位/浮点/`void` 必须拆成高位/低位或不可直调~~ → **已打通**：`AV/C`、`AV/Rust` 与 `AC` Cranelift 原生 PE 一致通过全部 `u32`/`i64`/`u64`/`f32`/`f64`/`char`/`void` 及负控验证 | 全部固定宽度整数、单/双精度浮点、`char` 与 `void` 在 AV/AC/A2R/A2C 全线一等通过 |

### P1：接入真实第三方 C / Rust 生态库的必备能力

| # | 缺口项 | 当前限制（源码事实） | 缺失的影响 | 目标形态 |
|---|---|---|---|---|
| **G-04** | **`#[repr(C)]` 结构体与枚举（`enum`/bitflags）跨界按值/引用传参和返回**（`PLAN-1306` 已完成 `FFI-2A`） | 保留 937 `LaneKind` 与 939 `FieldKind`/`ResKind::Rec` 遗留清单字节兼容；`PLAN-1306` 新增 `CFieldType`/`CStructDef`（MSVC x64 `layout()` 覆盖全 10 种标量/嵌套子结构体/定长数组 `[T; N]`）、`CEnumDef`（有符号/无符号 bitflags）、`ResKind::{RecVal, RecPtr, CEnum}`、`ResOut::{RecVal, CEnum}` 与 `ResourceSig::repr_c`，贯通 `auto-bindgen` (`c_import`/`rust_import`)、`core`（`.mut` 独占检查）、`av-core` Win64 寄存器/间接/`sret` 分发（含 `foreign.{bool,char,array-len}` 检查与失败回滚原子性）及 `native` Cranelift 原生 PE | ~~配置 struct 或状态码 enum 须扁平拆成标量参数~~ → **已打通**：真实 MSVC `cl.exe` `sizeof`/`__alignof`/`offsetof` 逐字节对拍一致，`AV/C`、`AV/Rust` 与 `AC` Cranelift 原生 PE 全绿通过 | 支持标准 C ABI 对齐与传值规则的 `record`/`enum`（含按值入参、按值返回与 `&`/`&mut` 借用） |
| **G-05** | **类型安全的不透明句柄（`extern type`）与 RAII 自动 `drop`**（`PLAN-1307` 已完成 `FFI-2B`） | 保留 939 `ResKind::Handle` 遗留句柄兼容；`PLAN-1307` 新增 `extern type <Name>` 名义类型、`OpaqueHandleDef`（`drop_symbol` + `drop_returns_i32`）、`ResKind::TypedHandle { def, consume }`、`ResOut::TypedHandle(def)`、`source.handle-use-after-move` 所有权消费检查、`foreign.null-handle` 诊断、`collections-runtime` `FOREIGN_HANDLE`（`mn_coll_handle_{new,raw,take}` 原子 disarm）、`AV` LIFO 帧析构、`AC` Cranelift 作用域/早退自动 `drop` 及 `auto-bindgen` `// auto-ffi-c handle` / `// auto-ffi handle`（`&H`/`&mut H`/`Box<H>` + `__f0_drop_<Name>`） | ~~不同资源句柄混用编译期无法拦截；忘记 `close` 直接泄漏~~ → **已打通**：`AV/C`、`AV/Rust` 与 `AC` Cranelift 原生 PE 均验证跨类型拒绝、`use-after-move` 拒绝、自动析构计数精确、消费不二次释放与零泄漏 | 外部资源声明为名义不透明类型并绑定 `drop`/清理函数，接入 Auto 所有权与作用域自动析构 |
| **G-06** | **结构化错误返回映射（`Result<T, E>` / `Option<T>`）**（`PLAN-1307` 已完成 `FFI-2B`） | `PLAN-1307` 新增 `StructuredReturn::{ResultI32, Option}`、`ResourceSig::structured_error`、`auto-bindgen` `ret=result:<T>` / `ret=option:<T>`（含 `ret=result:void`、`ret=option:handle:<H>` 与 Rust `Result<T, i32>` / `Option<T>`）、`core` 异构 `Result<T, int>`/`Option<T>` 解析、`av-core` 变体装箱与 `native` Cranelift `VariantPack`（含失败分支跳过 `Mut`/`Out` 提交的原子回滚） | ~~外部函数无法自然返回 `Result<str, Err>` / `Result<Handle, Err>`，也无法直接串联后缀 `.?`~~ → **已打通**：`AV/C`、`AV/Rust` 与 `AC` Cranelift PE 全通 `.?` / `.?(default)` / `is` / `try..catch` 与零泄漏回滚 | 支持哨兵/双槽/`(status, out)` 自动提升为 `Result<T, E>` / `Option<T>` |
| **G-07** | **摆脱手写 `// auto-ffi` 注释的真实头文件 / Crate 自动导入**（`PLAN-1308` 已完成 `FFI-2C`） | 保留既有 `c_import` / `rust_import` 注释路径全兼容；`PLAN-1308` 新增 `auto-bindgen::c_auto_import`（完整 C token 流与预处理声明提取、`extern "C"`、传递 `typedef` 链、`const char*` 零泄漏 CRT-free shim、非 `void` handle `drop` shim、变参/不安全跳过报告）与 `auto-bindgen::rust_auto_import`（基于 `syn` 离线 AST 解析未修改外部 Rust crate、`#[repr(C)]`/`#[repr(i32\|u32)]`/`Box<H>`/`Result`/`Option`/`&str`/`&[u8]`、`extern crate` shim 生成），及 `abi::{open_c_provider_auto, build_c_auto_dll, open_rust_crate_auto}` 与 `foreign.unsafe-raw-ptr` 显式能力门控（禁止按函数名猜测析构函数） | ~~不能直接 `use.c <sqlite3.h>` / `use.c <zstd.h>` 或直接引入现成 crates.io Rust crate，必须先手写注释封装~~ → **已打通**：未修改上游 `sqlite3.h`（3.46.0）与 `zstd.h` 风格库在 `AV/C` 与 `AC` Cranelift PE、未修改外部 Rust crate 在 `AV/Rust` 均跑通，且 `allow_unsafe` 受 `UNSAFE_RAW_PTR_CAP` fail-closed 拦截 | `auto-bindgen` 解析标准 C 头文件与 Rust 公共导出元数据（AST / rustdoc JSON / libclang 路线），自动生成安全/不安全分层绑定与 shim |

### P2：高阶互操作与多后端闭环

| # | 缺口项 | 当前限制（源码事实） | 缺失的影响 | 目标形态 |
|---|---|---|---|---|
| **G-08** | **通用回调（任意签名 + 闭包捕获 `userdata` + 可存储/跨线程）**（`PLAN-1309` 已完成 `FFI-3A`） | 保留 939 `ResKind::Callback` 与 `SYNC_CALLBACK` 兼容；`PLAN-1309` 新增 `CallbackVal`/`CallbackMode::{Sync, Storable}`/`CallbackSig`/`ResKind::GeneralCallback` 与 `STORABLE_CALLBACK_CAP`（`foreign.storable-callback`），贯通 `auto-bindgen`（`c_import`/`c_auto_import` 通用 typedef/fn-ptr、`rust_import` `extern "C" fn` 及邻接 `void*` `userdata` 配对与 `storable`）、`av-core::callback_bridge`（Win64 x86_64 `global_asm!` 静态 trampoline 池 + 代际 lease 注册表 + `SendClosureSnapshot` 跨线程调度）、`collections-runtime`（Win32 TLS `CURRENT_ENV` + 可重入 `RtGuard` + 256 槽/8 槽 `ace_cb_*` 注册表）及 `ace-native`（Cranelift C-ABI trampoline + `CreateClosure`/`EnvGet`/`CallClosure`），并在 `AV/C`、`AV/Rust`、`AC` PE 通过跨线程与撤回/过期 fail-closed 门禁 | ~~UI 事件回调、HTTP handler、SQLite 回调、`qsort`/遍历器无法直接传递带状态闭包~~ → **已打通**：多签名、`ViewText`/`ViewBytes`、`qsort`/`qsort_s`、捕获闭包与 Win32 `CreateThread` / `std::thread::spawn` 全绿，提前撤回与过期代际严格 fail-closed | 通用函数指针 + 显式 `userdata` ctx trampoline 与代际 lease 保护 |
| **G-09** | **类型化切片视图（`&[T]`/`&mut [T]`）与受控 `Ptr<T>`**（`PLAN-1310` 已完成 `FFI-3B`） | 新增 `SliceElem`（Scalar + 扁平 `#[repr(C)]` 记录）、`ResKind::TypedSlice { elem, role }`（`(ptr, elem_len)` 二元 ABI、`&mut [T]` Fallible 失败分支自动回滚）、`ResKind::RawPtr { elem, mutable }`（受 `UNSAFE_RAW_PTR_CAP` `foreign.unsafe-raw-ptr` 显式能力门控）及 `ResourceSig::typed_slices`；贯通 `auto-bindgen`（`c_import`/`c_auto_import`/`rust_import`/`rust_auto_import`）、`core`（`borrow`/独占检查）、`av-core`（对齐打包与失败回滚）、`native` Cranelift PE、`a2x-rust` 与 `a2x-c` | ~~`&[f32]` 向量、音频缓冲、`&[i32]` 批量入参必须绕道或不可用~~ → **已打通**：`AV/C`、`AV/Rust`、`AC` PE、`A2R` 与 `A2C` 全通 `&[f32]`/`&mut [i32]`/`SliceElem::Rec` 切片、`Err` 分支无损回滚与受控 `RawPtr` 能力负控 | 有界元素切片视图与受控不透明指针原语（显式 `unsafe`/能力门隔离） |
| **G-10** | **异步 FFI（`async`/`await` + `CancelScope`）与四端统一**（`PLAN-1310` 已完成 `FFI-3B`，`PLAN-1374` 复验终态边界） | 新增 `ASYNC_FFI_CAP`（`foreign.async`）与 `ResourceSig::async_completion`（规范 C 完成回调 `(done, ctx, cancel_flag) -> i32`）：`av-core`（UAF 安全 `ASYNC_WAIT_REGISTRY` + `async_done_trampoline` 对接 `CompletionPorts` `Registered -> Cancelled -> Released -> LateDropped`）、`collections-runtime`（256 槽 Win64 `SRWLOCK`/`CONDITION_VARIABLE` `ace_async_port_*` 端口表 + `late_dropped_count`）、`ace-native`（Cranelift 异步降级）及 `auto-bindgen`/`a2x-rust`/`a2x-c`（扩展宽标量、`ViewBytes`、`TypedSlice`、`RawPtr`、`RecVal`/`RecPtr`/`CEnum`、`TypedHandle`、`OwnedStr`/`OwnedBytes` 与异步等待器，开放 `A2C` `Family::Collections`） | ~~长耗时 C/Rust I/O 只能在同步调用内阻塞 VM；新 FFI 特性只在 AV 落地~~ → **已打通**：真实 OS 线程异步完成与中途中止防 UAF 丢弃在 `AV` 与 `AC` PE 全绿；`ffi_3b_slice_async_parity_1310` 同源程序在 `AV`/`AC`/`A2R`/`A2C` 四端输出完全一致；PLAN-1374 补证 A/B 迟到隔离、提交拒绝、完成优先于取消、超时后槽回收（见 §5.3） | `Completion` 对接 `async`/`await` 与 `CancelScope`；所有新增 FFI 能力均强制通过 AV + AC（Cranelift）+ A2R + A2C 一致性验证 |

---

## 4. 对后续标准库演进的直接收益

按照 [ACE FFI 能力补全路线图](../../design/strategy/ace-ffi-completion-roadmap.md) 落地后，标准库层面将立即获得四项直接收益：

1. **`avc` / `avrs` 告别字节泵模式**：`avc_file_rename(src, dst)`、直接返回 `Bytes` 的 `file_read` / `tcp_read` / `proc_capture`、直接返回 `i64` 时间戳替换高/低位双函数。
2. **零改造接入系统/第三方 C 库**：`libzstd`、`sqlite3.h`、图形/音视频 SDK 可不改上游源码直接经 `use.c` 消费，支撑“纯 Auto 自研基线 + 可选标准 FFI 加速”的双模架构。
3. **Rust 生态零包装复用**：普通 `use.rs` 可直接导出并调用常规 Rust crate 的函数与结构，无需每函数手工维护两处签名注释。
4. **端到端互操作对称**：同一套 `.at` 外部声明可在 `AV` 解释执行与 `AC`（Cranelift 直调）/ `A2R` / `A2C` 下保持一致类型与错误语义。

---

## 5. Post-FFI-3B 深度审计与长远优化项（2026-12-09，暂缓立项）

在 `PLAN-1310` 完成后，对全链路源码（`foreign-contract` / `auto-bindgen` / `av-core` / `collections-runtime` / `ace-native` / `a2x-rust` / `a2x-c`）执行了二轮隐藏缺陷盘点。其中高优先项已通过 [`PLAN-1311`](../../plans/archive/1311-ffi-p0-async-safety-hardening.md) 与 [`PLAN-1312`](../../plans/archive/1312-ffi-i16-u16-struct-ptr-cstr-rust-impl.md) 闭环，其余长远优化项按优先级留档并**暂缓实施**（已同步写入 [ACE FFI 能力补全路线图 §6](../../design/strategy/ace-ffi-completion-roadmap.md#6-post-ffi-3b-%E5%8A%A0%E5%9B%BA%E8%AE%B0%E5%BD%95%E4%B8%8E%E9%95%BF%E8%BF%9C%E4%BC%98%E5%8C%96%E8%B7%AF%E7%BA%BFphase-4--%E6%9A%82%E7%BC%93%E5%AE%9E%E6%96%BD)）：

### 5.1 已闭环 Post-FFI-3B 项

| 编号 | 原发现缺陷 | 闭环计划与结果 |
|---|---|---|
| **`D-01`** | Async FFI 在取消/超时路径下借用缓冲与 `cancel_flag` UAF；`ace_native` 过早 `release_acquired_bytes!()`；AC 64 槽复用重置 `cancel_flag` 与非单调超时 | ✅ [`PLAN-1311`](../../plans/archive/1311-ffi-p0-async-safety-hardening.md) 已闭环 |
| **`D-02`** | `CFieldType`/`SliceElem` 缺少 `i16`/`u16`；结构体缺少指针/`const char*` 字段及递归 `UNSAFE_RAW_PTR_CAP` 门控；`rust_auto_import` 跳过公开 `impl Type` 方法 | ✅ [`PLAN-1312`](../../plans/archive/1312-ffi-i16-u16-struct-ptr-cstr-rust-impl.md) 已闭环 |

### 5.2 长远优化留档清单（`L-01` ～ `L-08`，分项跟踪）

| 编号 | 优先级 | 现状定位（代码基线） | 长远优化方向 |
|---|---|---|---|
| **`L-01`** | P1 · 部分交付 | [AV 同步标量](linux-dynamic-scalar-provider.md)在 Spark AAPCS64 实测。SysV AMD64 已制备并验证分配。Win64 保留前四位置规则 | OS-102 V-09 验 GNU x64 实际调用，W2 验 Win64 DLL。macOS、聚合与回调未覆盖 |
| **`L-02`** | P1 · 分端验收 | [按值传参与返回](linux-aggregate.md)由 foreign-contract、AV 及 x64 Native 共用目标分类，含 AAPCS64 HFA、SysV 混合返回和内存参数 | GNU x64 实机归 OS-102 V-09，Win64 回归归 W2。未扩大 ARM64 静态运行时 |
| **`L-03`** | P1 · 分端交付 | [Linux 回调与完成端口](resource-and-callback-bridge.md#linux-ports) 已在 Spark AAPCS64 验证 AV、C/Rust、POSIX 和迟到回收。SysV AMD64 已制备。原无 userdata 64 槽保留 | OS-102 验 GNU x64，W2 验 Win64。直接 AC 的 ARM 静态外部归档与 POSIX 宿主仍待接入。扩槽与 macOS 另议 |
| **`L-04`** | P2 · **独立保持 OPEN（PLAN-1480 实盘核验）** | AV/AC 通用回调已交付并经 PLAN-1480 加固（锁外重入、64 槽 `pool_in_flight` 防复用、跨会话/CT 拦截、常驻与租约分账）；`a2x-rust/src/foreign_bridge.rs` 对 `ResKind::GeneralCallback` 保持具名拒绝（`a2r.foreign-unsupported` 显式标明 `GeneralCallback (L-04)`），`a2x-c` 维持原拒。全仓调用图实盘（`aac/`、`stdlib/`、`m6_bulk/`、`a2x-rust/`）证实当前 AA2R/1474 消费方为 **0** | 责任方：AA2R 外部桥负责人（`crates/a2x-rust/src/foreign_bridge.rs`）；重开条件：M7/AA2R 出现经准入消费 `ResKind::GeneralCallback` 的 Auto→Rust 服务时按同终态合同补齐 |
| **`L-05`** | P2 · **A2R 同步形态已验（PLAN-1474），A2C 保持原状态** | **A2R 已验（Spark ARM64 真实生成调用方，PLAN-1474）**：同步 `Result<T, i32>`（`Ok(0)`/`Err(-7)`）、同步 `Option<T>`（含 `Some(0)`/`None`/`Option<TypedHandle>`）、名义非 `Clone`/非 `Copy` RAII `A2xHandle_<Name>`（正常退出/早退/`.?` 传播/消费移交/借用，1× 析构 `live=0`，错型/消费后再用/非可选空句柄拒）、`OwnedStr`/`OwnedBytes` 析构、`TypedSlice` 回滚与边界、`CEnum` 与 `f0_panic_flag()` 隔离。**A2R 未验**：异步完成/可存储回调（归 PLAN-1480）、旧 `ResKind::Rec`（具名拒 `a2r.foreign-unsupported`）。**A2C 未触碰（不代签）**：维持 `TypedHandle` 退化为 `long long` 与 `exit(70)` 原状态 | A2R 异步形态交 PLAN-1480 按需收口；A2C RAII 与结构化返回待后续 A2C 专项单独验证 |
| **`L-06`** | P2 · **AV / Direct AC / A2R 已验（Spark ARM64，PLAN-1480），A2C 与 `select` 保留 OPEN** | **PLAN-1480 已交付（Spark ARM64）**：`CancelScope` 单调截止、父子继承、兄弟隔离、提交前零调用与跨线程在途取消已贯通 **Direct AC**（零 CRT `m6-async-probe --require-static --scope-cases` 8/8）、**AV**（`async_wait_*` 5/5 + `plan1405_callbacks` 8/8）与 **A2R**（`a2x_async_bridge` 代次单次取回 + `Condvar::wait_timeout` + 同步取消通知，`m6_callback_cancellation` 2/2 经真实 `rustc` 实跑含 32× `DEADLINE_NONE` 压测）。**剩余未关闭**：**A2C** 仍为 `SleepConditionVariableSRW(..., 0xFFFFFFFFu, 0)` 且不读 `cancel_flag`；多异步 `select` 与通用并发调度器协同挂起另列 | A2C 有限等待/取消待后续 A2C 专项验证；多异步 `select` 与通用调度器按后续里程碑另案 |
| **`L-07`** | P3 | C 结构体仍缺句柄/回调字段、`usize`/`isize`、`union`、位域、变参 `...`、`extern` 全局变量与函数式 `#define` 宏；`ResourceSig::params` 上限 16 物理槽；`rust_auto_import` 跳过 `pub use`/泛型/`async fn`/`Option`/`Vec`/`String` | 按真实大型生态（Vulkan/Win32/crates.io）需求逐步扩展 C/Rust 导入支持面与放宽槽位上限 |
| **`L-08`** | P3 | `AV` 每次 `TypedSlice` 分配 `AlignedBuf` 并拷贝；`A2R`/`A2C` 对 `&mut [T]` 固定分配 shadow buffer；异步 FFI 禁止借用指针 | 引入大缓冲区真零拷贝直借路径与异步 FFI 显式 owned/pinned buffer 协议 |

### 5.3 PLAN-1374 分端异步终态实测表（Win64 x64）

平台无关预期：每个已受理请求最多一个终态；等待方离开后，外部仍持有的缓冲、
取消标记和完成上下文必须活到最后一次外部访问；旧请求的迟到结果不能命中新请求；
提交拒绝只回收未移交资源。下表把该预期与 Windows 特定 API、返回码和槽数分开。
Linux/ARM64 没有本计划的实测结果，仍由 S4a～c 实施；不得把 Win64 结果复制为
Linux AArch64 结果。

| 端与实际入口 | 权限/目标 | 等待参数、实际触发点 | 结果/错误 | 支持级别与残留 |
|---|---|---|---|---|
| AV：`ForeignSession::execute` → `foreign_exec::call_dynamic` async 分支 | `ASYNC_FFI_CAP`；Win64 x64 | `waiter.cv.wait_timeout(..., min(remaining wall, 2ms))`；宿主 `CancelFlag` 或 `ExecLimits.wall` 触发，设 `waiter.cancel_flag` 并 `ports.cancel`；登记表保留至 `async_done_trampoline` | 成功 `Published` 一次；取消 `Cancelled`；迟到 `LateDropped`；纯函数提交拒绝 `Infra(foreign.async-status)`，普通 fallible 受理后非零完成 `Trap(ForeignStatus)`，不提交输出 | 已验宿主等待取消/墙钟；不新增 Auto 语法级 `CancelScope` 承诺。port 的 `Released` 不是 waiter/cancel flag 回收 |
| AC 直接 PE：`ace-native` lowering → `ace_async_port_*`（`collections-runtime`，256 槽，Win64 SRWLOCK/CV） | `ASYNC_FFI_CAP`；Win64 PE | 生成代码固定 `timeout_ms=-1`；底层 `ace_async_port_wait` 支持有限毫秒超时，返回 `-2147483641`；生成代码无 `ace_async_port_cancel`/有限超时调用 | 生成成功路径 V05 实跑；底层取消/超时/迟到/复用/abort_submit 由 V06 的 C 入口 PE 实跑；受理后失败走宿主失败 | 语言级取消、超时、select 未接（L-06）。不把底层 API 可调用写成语言入口承诺 |
| A2R：`ace-a2x-rust::foreign_bridge` 生成 wrapper → `rustc` | `ASYNC_FFI_CAP`；Win64 x64 C ABI | `Condvar::wait` 无超时；传入 `cancel_flag` 指针但生成代码不读取；无取消/超时入口 | 成功 `Ok(value)`（V05 实跑）；提交/完成非零 `AutoTrap::Foreign`，不执行写回（代码路径核对）；回调原始 `Arc` 引用只消费一次 | V05 成功实跑；无语言级取消/超时/多请求交错（L-06） |
| A2C：`ace-a2x-c::lower_coll`/`lower_rt` 生成代码 → `cl.exe` | `ASYNC_FFI_CAP`；Win64 x64 C ABI | `a2x_async_slot_wait` 中 `SleepConditionVariableSRW(..., 0xFFFFFFFFu, 0)`；传入 `cancel_flag` 但生成代码不读取；无取消/超时入口 | 成功返回（V05 实跑）；提交/完成非零 `ace_foreign_fail(status)` 退出 70（代码路径核对）；不使用 `collections-runtime` 的 256 槽表 | V05 成功实跑；无语言级取消/超时/多请求交错（L-06） |
