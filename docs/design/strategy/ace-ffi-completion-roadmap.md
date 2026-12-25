# ACE FFI 能力补全路线图（ACE FFI Completion Route）

**联合 M6 与 AMP。** 按 [Design 79 的调用权限](../79-amp-unified-meta-programming.md#amp-m4-m6)，在现有调用清单中区分编译器服务、编译期脚本和运行期程序。用已有双向调用核对权限、会话代次和取消后的释放，另核运行期可用的外部操作在未获编译期授权时没有执行。把适用样本、实际拒绝阶段和未覆盖路径交给 M7。

<a id="v06-m6"></a>

## 联合 M6 · AACE 迁移前的 Rust FFI 验收（2026-12-13）

[联合 M6 分批路线](v06-m6-delivery-roadmap.md)维护当前进度、依赖和出口。下表第 1 项交首批 1468，第 2～4 项由首批 1469～1471 与[第二批](v06-m6-delivery-roadmap.md#services)承接，第 5～6 项由[第三批](v06-m6-delivery-roadmap.md#exit)统一复验。

[Design 78 §3](../78-v06-aace-and-product-architecture.md#ffi)规定调用边界。[M6](../../roadmap-v0.6.md#joint-m4-m13)是 v0.6 独立里程碑。1303～1312 的已交部分作为起点，原 Phase 编号保持。先读取 M4/M5 的模块清单和 [L-01～L-08](../../specs/auto-abi/ffi-capability-gap-audit.md)，按当前代码和实际调用复核。下列为待验工作，不预判旧差距全部仍在，也不要求实现任意 Rust API。

| 顺序 | 分析与加固范围 | 代表性验收 |
|---|---|---|
| 1. 盘点 | 枚举编译器、VM、转译器、AGE、UI、LSP 与 SDK 的正反向调用。标明 Rust crate、生成绑定、进程协议、ABI、平台及隐含的手写前端依赖。 | 每个消费方有可回放输入、预期、现状、缺口、所有者与关闭条件。先锁目标和预算。 |
| 2. 导入与装配 | 验证公开方法、具体类型实例、文本/字节、切片、结构体、枚举、可选值与错误结果。复杂签名可由显式适配器转换。核 Cargo 锁、生成物身份、库分发和依赖更新。 | AV、AC、A2R 同源调用真实 provider，覆盖参数分类、返回布局、非 ASCII、空值和拒绝路径。错签名、错库、过期绑定受控失败。 |
| 3. 数据与资源 | 验证借用、转移、句柄、跨代失效、批量传输、复制回退、自动析构及 panic 隔离。复用 1338 的适用反例。 | 成功、异常、取消、重载和会话关闭都检查最后持有者、恰好一次释放和内存上界。不能靠逐字节调用满足批量接口。 |
| 4. 双向与异步 | Rust 宿主调用 Auto 服务，覆盖注册、回调、跨线程通知、重入、超时、取消、注销和迟到结果。按需采用版本化消息或 ABI。 | 用 AGE/AutoUI 编译与事件会话、AV 调度、ROS2 视图验证。服务关闭后旧回调不可作用于新会话。M6 验现有依赖，不等待 M11～M13 的完整语言扩展。 |
| 5. 目标与成本 | M6 在 Spark 验 AAPCS64，M8.5-C、D 分别验 Win64 和 SysV AMD64。分别核回调、等待和原生依赖，保留 ROS2 的实板义务。 | 对照直接 Rust、AV、原生 AC、A2R 的同一工作量，量化调用数、吞吐、延迟、复制量、峰值与回收。覆盖大模块后端、重复编译/缓存、图形帧批次和长期宿主。 |
| 6. 自举预演 | 用现有工具和 AAC 对照编译所需声明、适配层和最小真实消费者，验证 Rust 工程中原生依赖可独立装配。 | 交 M7 一份可复验的接口/平台矩阵、失败反例与性能基线。M7 用 AAC 各代、AAV、AA2R 重验，M8 再检查无 RACE 的完整宿主。 |

**[M6 本机验收和 ABI 交接](v06-m4-m13-platforms.md#m6)**　仅在 Spark 签收共享绑定、样本、Linux 实现与 AAPCS64。M7 依赖按 Spark 本机所需的服务逐项消除。新约定须记录各目标的预期和反例，异机实测不作 M6 前置。M8.5-B 核来宾运行库，C 核 Win64，D 核 SysV AMD64。各目标用真实 Rust 对端对照混合整浮点参数、聚合返回、注销后迟到和资源余额。目标 ABI 决定预期，错架构库在调用前拒绝。M3.5 已通过的项核版本后复用，按 M6 实际消费者补差。各机以自己的直接 Rust 路径作成本对照。

<a id="m35-ffi"></a>

**2026-12-17 · M3.5 恢复 Phase 4A 的 Linux 范围。** [S4a～S4c](v06-m35-delivery-roadmap.md#later)分别负责动态分发、聚合布局、回调与异步端口。按 [Design 83 §4](../83-spark-native-linux-and-arm64.md#native) 对照 AAPCS64 和 SysV AMD64，保留 Win64 原控制。1373、1374 只交现有合同样本。S1 的基础标准库先验已有可用能力。macOS、扩展槽数、4B/4C 不随此项自动启动。M6 按采用版本验证三组件实际依赖的双向调用与生命周期，未覆盖部分按原范围接续。

M6 出口按消费方逐项判定。必需项未通过须修复或证明等价的独立服务已通过同一验收。未用特性保留依据和后续触发条件，不能将未执行的平台算作通过。旧阶段的完成状态只覆盖原范围。

## 已交基线与原分期

> **状态**：`completed (Phase 1~3 + 加固)` · 主线 8 切片及 Post-FFI-3B 优先加固（`PLAN-1303` ～ `PLAN-1312`）已完成；Phase 4A 的 Linux 部分纳入 M3.5，其余按需触发
> **现状审计基线**：[ACE FFI 语言能力差距审计](../../specs/auto-abi/ffi-capability-gap-audit.md)（G-01 ～ G-10）
> **关联架构与下游消费**：
> - [Design 41：统一接口元数据、Foreign Interface IR 与跨 ABI 架构](../41-interface-metadata-and-foreign-abi.md)
> - [auto-abi 现状总览](../../specs/auto-abi/project.md)
> - [标准库原生 FFI 依赖分发与本地加载架构](../stdlib/stdlib-native-ffi-distribution.md)
> - [ACE / Native 标准库自研与 FFI 边界审计](../../specs/stdlib/design/ace-native-vs-ffi-audit.md)

---

## 1. 路线定位与基本原则

本路线是一条独立于“标准库单点补功能（`PLAN-1300/1301/1302`）”的**编译器与语言基础设施专线**，专门系统性消除当前 `use.c` / `use.rs` 停留在早期 F0 固定签名集合导致的结构性语言瓶颈。

### 核心原则（Invariants）
1. **向后兼容优先**：既有 `use.c avc`（21 模块）与 `use.rs avrs`（25 模块）及现有 F0/937/938/939/967 用例全部零回归保持。
2. **先通用呼吁面，后复杂类型与零注释导入**：优先解除多参数、完整标量与 `str`/`Bytes` 返回三大硬限制（收益覆盖 80% 真实调用场景），再扩展结构体、RAII 资源、`auto-bindgen` 自动解析、通用闭包回调与异步 FFI。
3. **四端一体贯通**：每个切片必须明确定义 **语义合同 → `foreign-contract` / `core` → `AV` (`foreign_exec` / `foreign_source`) → `AC` (Cranelift 原生直调) → `A2R` / `A2C`** 的协同变更，避免只在单一后端打通。
4. **安全/不安全显式边界**：自动导入的原始外部函数保留显式能力/生命周期约束；拥有权与 `drop` 契约必须在合同层可校验，禁止靠命名猜测释放配对。

---

## 2. 总体依赖图与三阶段分期

```mermaid
flowchart LR
  BASE["当前基线: F0 12 变体 + PLAN-1301/1302"] --> FFI1A["✅ FFI-1A: 通用多参数 ABI 与分发 (PLAN-1303)"]
  FFI1A --> FFI1B["✅ FFI-1B: 完整标量 i64/u64/u32/f32/f64/char/void (PLAN-1304)"]
  FFI1A --> FFI1C["✅ FFI-1C: Owned str / Bytes 直接传参与返回 (PLAN-1305)"]
  FFI1B --> FFI2A["✅ FFI-2A: repr(C) 结构体与枚举跨界 (PLAN-1306)"]
  FFI1C --> FFI2B["✅ FFI-2B: 类型化不透明句柄 RAII + Result/Option (PLAN-1307)"]
  FFI2A --> FFI2C["✅ FFI-2C: auto-bindgen 零注释解析 .h / Rust crate (PLAN-1308)"]
  FFI2B --> FFI2C
  FFI2B --> FFI3A["✅ FFI-3A: 通用闭包/userdata 回调（含可存储/跨线程） (PLAN-1309)"]
  FFI2C --> FFI3B["✅ FFI-3B: 类型化切片 &[T] / 异步 FFI / 四端统一门禁 (PLAN-1310)"]
  FFI3A --> FFI3B
  FFI3B --> P1311["✅ P0 异步安全与生命周期加固 (PLAN-1311)"]
  P1311 --> P1312["✅ i16/u16 + 结构体指针/CStr + Rust impl 方法 (PLAN-1312)"]
  P1312 -.->|"Phase 4A · Linux 交 M3.5"| FFI4A["⏳ FFI-4A: SysV/ARM64 ABI 与非 Windows 回调/异步端口"]
  P1312 -.->|"Phase 4B · 暂缓"| FFI4B["⏳ FFI-4B: A2R/A2C 回调/RAII/Result 与异步 CancelScope"]
  P1312 -.->|"Phase 4C · 暂缓"| FFI4C["⏳ FFI-4C: 大型生态扩展与 TypedSlice 零拷贝"]
```

---

## 3. 分阶段交付切片与验收门禁

### 第一阶段（Phase 1 · `FFI-1`）：通用调用面与基础值通道（P0 突破，最高优先级）

> **阶段目标**：彻底拆除 `ForeignCallable` 12 变体硬编码与单字节读取限制，使任意多参数、完整标量与直接返回 `str`/`Bytes` 成为日常能力。

| 切片 | 覆盖缺口 | 核心交付内容 | 主要涉及 Crate / 文件 | 验收门禁（Oracle） |
|---|---|---|---|---|
| **`FFI-1A`：通用多参数签名与动态/原生分发**（✅ `PLAN-1303` 已完成） | `G-01` | 新增 `ForeignCallable::Dynamic(DynamicCallable)` 与 `dispatch_dynamic`（`0..=16` 参数、`<=16` u64 ABI 槽位），解除 `auto-bindgen` 单 `&str`/4 参数上限，打通 `AV/C`、`AV/Rust` 与 `AC` Cranelift 多参数与栈溢出传参 | `foreign-contract`、`av-core/src/{foreign_exec,av}.rs`、`av/src/foreign_source.rs`、`auto-bindgen/src/rust_import.rs`、`abi/src/rust_provider.rs` | `ffi_1a_multiarg_1303`：`0` 参、`6` 标量栈传参、`(str, str)->bool`、乱序 `7` 槽混排、fallible 多参与第 2 个 `&str` UTF-8 负控在 `AV/C`/`AV/Rust`/`AC` 原生 PE 一致通过 |
| **`FFI-1B`：完整标量类型矩阵**（✅ `PLAN-1304` 已完成） | `G-03` | 在保持 `LaneKind`（937）冻结的前提下，通过 `ResourceSig::wide_scalars`、`PhysLane::F32`/`PhysRet::Xmm0F32`、`ResKind`/`ResOut`、`auto-bindgen` (`c_import`/`rust_import`)、`av-core` Win64 GP+FP 动态分发（含栈溢出与 `foreign.char` 检查）及 `native` Cranelift 直调全面开放 `u32`/`i64`/`u64`/`f32`/`f64`/`char`/`void` | `foreign-contract`、`core`、`source-query`、`lowering`、`av-core`、`native`、`auto-bindgen`、`abi` | `ffi_1b_wide_scalars_1304` + `foreign_exec`：`u32`/`i64`/`u64` 越 32 位边界、`f32`/`f64` 寄存器+栈溢出混排与 `-0.0` 位精确保留、Unicode 标量含 `'🚀'` 与无效代理 `0xD800` 负控、`void`、`fallible i64` 在 `AV/C`/`AV/Rust`/`AC` 全绿 |
| **`FFI-1C`：拥有权 `str` / 二进制 `Bytes` 直接返回与传入**（✅ `PLAN-1305` 已完成） | `G-02` | 建立 `AceOwnedBuf` `{ptr, len, cap, drop}` 跨界零泄漏所有权转移协议、新增 `ResKind::ViewBytes`（`List<u8>` / `&[u8]` / `const ace_byte_t*, uint64_t`）、`ResOut::{OwnedStr, OwnedBytes}`（pure & fallible）、`ResourceSig::owned_bytes`、`auto-bindgen` `Str`/`Bytes` 双向导入、`Str -> str` 隐式借用适配，并在 `avc/fs` 与 `avrs/file` 新增 `*_file_rename2` / `*_file_read_str` / `*_file_write_bytes` / `*_file_read_bytes`（保留全部遗留符号兼容） | `foreign-contract`、`core`、`av-core`、`text-runtime`、`collections-runtime`、`native`、`auto-bindgen`、`abi`、`stdlib/ace/{avc,avrs}` | `ffi_1c_owned_str_bytes_1305`（`V-01 AV/C`、`V-02 AV/Rust`、`V-03 AC` Cranelift PE、`V-04 avc/avrs` dogfooding）：含 `0x00`/`0xFF`/`0xFE` 与 `'🚀'` 往返、fallible trap、无效 UTF-8 `"foreign.utf8"` 负控与 `g_allocs == g_drops` 零泄漏全绿 |

---

### 第二阶段（Phase 2 · `FFI-2`）：复合类型、资源安全与零注释自动导入（P1 工程化）

> **阶段目标**：支撑不修改第三方 C/Rust 源码直接 `use.c` / `use.rs` 引入真实外部库，具备名义句柄安全、结构体布局互操作与 `Result` 错误集成。

| 切片 | 覆盖缺口 | 核心交付内容 | 主要涉及 Crate / 文件 | 验收门禁（Oracle） |
|---|---|---|---|---|
| **`FFI-2A`：`#[repr(C)]` 结构体与枚举跨界互操作**（✅ `PLAN-1306` 已完成） | `G-04` | 保持 937 `LaneKind` 与 939 `FieldKind`/`ResKind::Rec` 兼容；新增 `CFieldType`（10 种标量、嵌套 `Struct`、`Array`）、`CStructDef::layout()`（MSVC x64 对齐/偏移/尾填充）、`CEnumDef`、`ResKind::{RecVal, RecPtr, CEnum}`、`ResOut::{RecVal, CEnum}` 与 `ResourceSig::repr_c`，打通 `auto-bindgen` (`c_import` 多行 `typedef struct`/`enum`/位掩码与 `rust_import` `#[repr(C)]`/`#[repr(i32\|u32)]`)、`core`、`av-core`（Win64 寄存器 `<=8B` 2 的幂 vs 间接与隐藏 `sret` + `Mut`/`Out` 原子回写 + `foreign.{bool,char,array-len}`）与 `native` Cranelift PE | `foreign-contract`、`core`、`av-core`、`native`、`auto-bindgen`、`abi`、`a2x-{rust,python,c}` | `ffi_2a_repr_c_struct_enum_1306`：`v01` 真实 MSVC `cl.exe` `sizeof`/`__alignof`/`offsetof` 逐字节对拍 + `v02 AV/C`（含边界/Trap 原子性）+ `v03 AV/Rust` + `v04 AC` Cranelift 原生 PE 一致通过 |
| **`FFI-2B`：类型化不透明句柄 RAII 与结构化错误**（✅ `PLAN-1307` 已完成） | `G-05`, `G-06` | 新增名义不透明类型 `extern type <Name>`（编译期拦截跨类型混用与 `source.handle-use-after-move`）及 `OpaqueHandleDef`/`ResKind::TypedHandle`/`ResOut::TypedHandle`，支持 `// auto-ffi-c handle`（`drop=`、`consume=`）与 `// auto-ffi handle`（`&H`/`&mut H`/`Box<H>` + `__f0_drop_<Name>`）作用域退出/早退/panic 自动析构与 `consume` 原子 disarm；新增 `StructuredReturn::{ResultI32, Option}` 将外函数状态/空指针直接映射为 `Result<T, int>` / `Option<T>`（贯通 `.?` / `.?(default)` / `is` / `try..catch`、`Mut`/`Out` 失败回滚、`foreign.null-handle`、`collections-runtime` `FOREIGN_HANDLE`、`AV` 与 `AC` Cranelift PE） | `foreign-contract`、`core`、`lowering`、`av-core`、`collections-runtime`、`native`、`auto-bindgen`、`av`、`abi`、`a2x-*` | `ffi_2b_typed_handle_raii_result_1307`：`v01` 编译期跨句柄误用与 `use-after-move` 拒绝、`v02 AV/C`、`v03 AV/Rust`、`v04 AC` Cranelift PE 与 `v05 foreign.null-handle` 全绿通过（`live == 0` 零泄漏、消费不二次释放） |
| **`FFI-2C`：`auto-bindgen` 零注释自动导入真实 `.h` 与 Rust Crate**（✅ `PLAN-1308` 已完成） | `G-07` | C 侧新增 `c_auto_import`（真实 `cl /EP` 预处理流 tokenizer/parser、`extern "C"`、传递 `typedef` 链、结构体/枚举/显式句柄 + 非 `void` 析构包装、CRT-free `const char*` shim、`ViewBytes`、变参跳过、禁止命名猜测析构）；Rust 侧接入 `syn` 实现 `rust_auto_import`（零注释读取未修改 Rust crate `Cargo.toml` + `src/lib.rs`、`#[repr(C)]`/`Box<H>`/`Result`/`Option`/泛型 async 跳过、`extern crate` shim）；原生与 `unsafe fn`/裸指针统一门控在 `foreign.unsafe-raw-ptr` 显式能力上 | `crates/auto-bindgen/src/{c_auto_import,rust_auto_import,lib}.rs`、`foreign-contract`、`core`、`av`、`abi/src/{ctool,rust_provider}.rs` | `ffi_2c_auto_bindgen_1308`：未修改上游 `sqlite3.h`（3.46.0）+ `sqlite3.c`（`AV/C`）、`zstd.h` 风格库含 `ZSTD_CCtx` RAII（`AV/C` + `AC` PE + `UNSAFE_RAW_PTR_CAP` 负控）及未修改外部 Rust crate（`AV/Rust` + 能力负控）全部通过，零遗留回归 |

---

### 第三阶段（Phase 3 · `FFI-3`）：高阶互操作与四端完全闭合（P2 完整生态）

> **阶段目标**：补齐带状态回调、零拷贝 typed slice 与异步 FFI，完成 `AV` / `AC` / `A2R` / `A2C` 四端完全一致性收口。

| 切片 | 覆盖缺口 | 核心交付内容 | 主要涉及 Crate / 文件 | 验收门禁（Oracle） |
|---|---|---|---|---|
| **`FFI-3A`：通用回调与闭包 `userdata` 桥**（✅ `PLAN-1309` 已完成） | `G-08` | 保留旧 `ResKind::Callback` 全兼容；新增 `CallbackVal` / `CallbackMode::{Sync, Storable}` / `CallbackSig` / `ResKind::GeneralCallback` / `ResourceSig::general_callbacks` 与 `foreign.storable-callback` 能力门控；打通 `auto-bindgen`（`c_import`/`c_auto_import` 通用 typedef 与 fn-ptr、`rust_import` `extern "C" fn`、`void*` `userdata` 配对、`storable`）、`av-core::callback_bridge`（Win64 x86_64 `global_asm!` 静态 trampoline 池 + 256 槽代际 `CallbackLeaseRegistry` + `SendClosureSnapshot`）、`collections-runtime`（Win32 TLS `CURRENT_ENV` + 可重入 `RtGuard` + `ace_cb_*` TLS 栈与租约注册表）与 `ace-native`（Cranelift C-ABI trampoline + `CreateClosure`/`EnvGet`/`CallClosure`） | `foreign-contract`、`core`、`av-core/src/{callback_bridge,foreign_exec,av}.rs`、`collections-runtime`、`native`、`auto-bindgen`、`abi` | `ffi_3a_general_callback_1309`：`v01 AV/C`（`c_import` + `c_auto_import` 多签名/`f64`/`ViewText`/`ViewBytes`/`qsort`/`qsort_s`/闭包累加/缓存 `Sync` fail-closed）、`v02 AV/C`（`STORABLE_CALLBACK_CAP` + `CreateThread` + 撤回/代际失效）、`v03 AV/Rust`（`std::thread::spawn` + 租约撤回）、`v04 AC` PE 全通，及 `v05` 遗留零回归 |
| **`FFI-3B`：类型化切片视图、异步 FFI 与四端统一**（✅ `PLAN-1310` 已完成） | `G-09`, `G-10` | 新增 `SliceElem`/`ResKind::TypedSlice`（标量与 `repr(C)` 扁平记录 `&[T]`/`&mut [T]` + `Err` 分支原子回滚）、`ResKind::RawPtr`（`UNSAFE_RAW_PTR_CAP` 能力门控）与 `ASYNC_FFI_CAP`/`ResourceSig::async_completion`；打通 `av-core`（UAF 安全异步注册表 + `CompletionPorts` 取消与 `LateDropped`）、`collections-runtime`（64 槽 Win32 `SRWLOCK`/`CONDITION_VARIABLE` `ace_async_port_*` 端口表）、`ace-native`（Cranelift 降级）、`auto-bindgen`、`ace-a2x-rust` 与 `ace-a2x-c`（含 `Family::Collections` FFI 支持） | `foreign-contract`、`core`、`av-core`、`collections-runtime`、`native`、`auto-bindgen`、`a2x-rust`、`a2x-c`、`abi` | `ffi_3b_slice_async_parity_1310`（`v01` ～ `v05`）：`AV/C` (`c_auto_import`)、`AV/Rust` 失败回滚、`AV`/`AC` OS 线程异步完成与取消防 UAF 丢弃、`AC` PE 切片与裸指针，及 `AV`/`AC`/`A2R`/`A2C` 同源四端全一致通过 |

---

## 4. 标准库与生态的阶段性收益矩阵

| 里程碑 | 解锁的语言/ABI 能力 | 标准库与生态直接收益 |
|---|---|---|
| **`FFI-1` 完成后** | 多参数、`i64/u64/f32/f64/void`、直返 `str`/`Bytes` | `avc`/`avrs` 取消字符串拼接和 `read_byte` 字节泵，新增直接返回 `str`/`Bytes` 的高人体工程学 L1 API；`zstd` 可选 FFI 可直接以 `Bytes -> Result/Bytes` 单次完成压缩解压 |
| **`FFI-2` 完成后** | `repr(C)` struct/enum、RAII 句柄、`Result<T, E>`、无注释 `.h`/crate 导入 | 可零包装直接 `use.c <sqlite3.h>` / `use.c <zstd.h>` / OS SDK 头文件，句柄自动防泄漏，彻底消除手写千行桥接注释的成本 |
| **`FFI-3` 完成后** | 通用闭包回调、`&[T]` 零拷贝切片、异步 FFI、四端全通 | 支撑图形/UI/音频/HTTP/数据库驱动级的完整 C/Rust 生态库双向互操作，`AV` 开发态与 `AC` 原生发布态能力一致 |

---

## 5. 启动纪律（Plan 建档约定）

- 本路线实施时按 **1 个切片 = 1 个独立 Plan**（或依实际改动量拆分为小 Plan）在 `D:/autostack/.wt/lang-<NNN>/auto-lang` 专属 worktree 中推进，遵循 `AGENTS.md` 的 L1/L2 流程与独立复审门禁。
- **阶段收口（2026-12-09）**：Phase 1～3（`PLAN-1303`～`1310`）及 Post-FFI-3B 加固（`PLAN-1311`～`1312`）已全部合入 `master` 并归档；以下 Phase 4+ 长远优化项**暂不立项实施**，仅作架构与能力演进基线留档，待出现跨平台发布、A2R/A2C 生产化或重生态需求时再按优先级拆包重启。

---

## 6. Post-FFI-3B 加固记录与长远优化路线（Phase 4+ · 分项实施）

### 6.1 已完成的 Post-FFI-3B 加固与覆盖补齐

| 计划 | 状态 | 核心交付与验证结论 |
|---|---|---|
| [`PLAN-1311`](../../plans/archive/1311-ffi-p0-async-safety-hardening.md) | ✅ `archived` | **P0 异步并发与生命周期加固**：`ResourceSig::validate()` 拒绝 `async_completion` 携带借用/栈生命周期参数并锁定 `phys_param_count() <= 16`；AV `ASYNC_WAIT_REGISTRY` 禁止未完成槽位驱逐（`cancel_flag` 防 UAF，`MAX_LIVE_ASYNC_WAITS = 4096`）；AC `collections-runtime` 扩至 `ACE_ASYNC_PORT_CAP = 256`、`CANCELLED` 仅由 `ace_async_port_complete` 回收（累计 `late_dropped`）并引入 `GetTickCount64` 单调截止时间，`native` 延后 `release_acquired_bytes!()` 至 `ace_async_port_wait` / `ace_async_port_abort_submit` 之后。 |
| [`PLAN-1312`](../../plans/archive/1312-ffi-i16-u16-struct-ptr-cstr-rust-impl.md) | ✅ `archived` | **`i16`/`u16` + 结构体指针/`const char*` 字段 + Rust `impl` 方法**：新增 `CFieldType::{I16, U16, RawPtr, CStr}`、`SliceElem::{I16, U16}`、递归 `requires_unsafe_raw_ptr()`（`UNSAFE_RAW_PTR_CAP` 门控）、`async_completion` 对含 `CStr` 结构体拒收；`rust_auto_import` / `rust_import` 新增 `RustImplCall` 自动拍平公开 `impl Type` 方法为 `Type_method(...)`；打通 `AV`/`AC`/`A2R`/`A2C` 四端 `I16`/`U16`/`RawPtr`/`CStr` 封送及 `AV`/`AC` Rust `impl` 实测。 |

### 6.2 分平台后续路线

| 阶段 | 优先级 | 编号 | 目标与技术路线 | 触发条件 |
|---|---|---|---|---|
| **Phase 4A：跨平台 ABI 与 Trampoline 完备化** | P1 | `FFI-4A.1` | [1398 · AV 动态标量与浮点](../../specs/auto-abi/linux-dynamic-scalar-provider.md) 已交 AAPCS64 实测和 SysV AMD64 制备。C 与 Rust 受检调用及两种独立消费者分开验证 | GNU x64 运行待 OS-102 V-09，Win64 DLL 待 W2，macOS 另排 |
| | P1 | `FFI-4A.2` | [1403 · 结构体按值调用](../../specs/auto-abi/linux-aggregate.md) 已交 AAPCS64 受检调用、HFA、直接及间接返回和独立 C↔Rust 对照。SysV AMD64 按八字节分组，已核 AV 分配、Native 对象和交叉制备 | GNU x64 实机待 OS-102 V-09，Win64 回归待 W2，未扩 ARM64 静态运行时 |
| | P1 | `FFI-4A.3` | [1405 · Linux 通用回调与 POSIX 等待](../../specs/auto-abi/resource-and-callback-bridge.md#linux-ports) 已交 Spark AV 跨线程回调、单调等待、取消、迟到与回收，保留无 userdata 64 槽。SysV 已制备 | GNU x64 实机待 OS-102 V-09，Win64 待 W2。直接 AC 的外部归档与 pthread 宿主见 D-1405-01。扩槽和 macOS 另议 |
| **Phase 4B：四后端完全齐平与异步调度融合** | P2 | `FFI-4B.1` | **`A2R` / `A2C` 通用闭包回调（`GeneralCallback`）**：在 `a2x-rust` 与 `a2x-c` 补齐 `ResKind::GeneralCallback`（同步栈闭包与跨线程可存储 lease 桥接），不再直接拒收。 | `A2R`/`A2C` 消费含回调的第三方 C/Rust 库时 |
| | P2 | `FFI-4B.2` | **`A2R` / `A2C` RAII 句柄与结构化 `Result`/`Option`**：为 `A2R`/`A2C` 的 `TypedHandle` 生成真实作用域析构包装（Rust RAII `Drop` wrapper / C scoped cleanup），并将 `StructuredReturn::{ResultI32, Option}` 映射为可捕获 `Result<T, i32>` / `Option<T>` 变体，取代 `AutoTrap::Foreign` / `ace_foreign_fail` (`exit(70)`)。 | `A2R`/`A2C` 作为生产发布后端承载外部资源管理时 |
| | P2 | `FFI-4B.3` | **异步 FFI 取消、超时与语言调度器融合**：解除 `AC` 固定 `timeout_ms = -1` 及 `A2R`/`A2C` 无限阻塞等待，将异步 FFI 句柄接入语言级 `CancelScope`、显式超时与多异步调用并发 `select` / scheduler 非阻塞挂起。 | 异步网络/IO 标准库统一合入语言调度器时 |
| **Phase 4C：大型生态覆盖与零拷贝深化** | P3 | `FFI-4C.1` | **C 类型与头文件表面再扩面**：在 `CFieldType` 中补齐嵌套句柄/回调指针字段及 `usize`/`isize`，并评估支持 C `union`、bitfields、受控变参（如 `printf`/`ioctl`）、`extern` 全局变量与简单函数式 `#define` 宏；按需放宽 `ResourceSig::params` 16 物理槽硬上限。 | 对接 Vulkan/Win32/POSIX 等重型 C SDK 时 |
| | P3 | `FFI-4C.2` | **Rust 自动导入深度覆盖**：在 `impl Type` 拍平基础上，补齐 `pub use` 跨模块重导出发现、`Option<T>` / `Vec<T>` / `String` 常见所有权参数适配、显式白名单泛型单态化 shim，以及原生 Rust `async fn` 自动桥接至 `CompletionPorts`。 | 直接消费复杂 crates.io Rust 生态库时 |
| | P3 | `FFI-4C.3` | **大缓冲区零拷贝与 pinned 异步协议**：消除 `AV` 每次 `TypedSlice` 调用堆分配 `AlignedBuf` 拷贝与 `A2R`/`A2C` 对非 fallible `&mut [T]` 的无条件 shadow 拷贝（提供可验证对齐切片直借通道）；为异步 FFI 引入显式 owned/pinned buffer 协议以支撑零拷贝大载荷异步 I/O。 | 音视频帧、张量或高吞吐流式 I/O 成为瓶颈时 |
