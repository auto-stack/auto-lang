# auto-ac Linux 原生平台与静态 ELF（PLAN-1040、1391、1404）

> Status: active（2026-11-14 PLAN-1040 交付）。同一普通 Auto 源经共享前门/MIR 可在
> Linux x86-64 生成静态 ELF（自有入口 + 直接内核调用）并在真实 Linux 内核环境执行；
> Windows 原生路径与合同不变。本稿为当前事实与约束的规范源，验收环境证据见
> 归档 PLAN-1040。

## 1. Linux x86-64 交付面

- **目标**：`x86_64-unknown-linux-gnu`（System V 调用约定载体）为第二个正式 mn 目标；
  身份轴（triple/ABI/runtime）与 Windows 目标互不共享（`native/src/mn_target.rs`、
  `config.rs`）。Windows 车道冻结不变。
- **产物**：静态 ELF64 ET_EXEC——无 `PT_INTERP`、无 `PT_DYNAMIC`/`DT_NEEDED`、无未解析
  符号（`platform_io_linux.rs::audit_elf_dependencies` 拒绝三者；链接失败本身是未定义
  外部的第一证人）。
- **入口/退出**：原始机器码 `_start` 三件套（`linux_support.rs`）：栈 16 对齐、内核栈
  auxv 走读取 `AT_PAGESZ` 入 `mn_pagesz`、`call ac_start`；退出走 `mn_exit` =
  `exit_group` 裸 syscall（编号 231），陷阱出口 70 不变。`mn_syscall1..6` 为 System V
  入、内核 ABI 出（rax=nr；rdi/rsi/rdx/r10/r8/r9；rcx/r11 破坏）的短机器码 stub——
  编译器生成并装入目标对象，不构成第二语义管线。
- **链接**：同一 rust-lld 二进制以 `-flavor ld` GNU 风格链接；无 SDK/导入库/CRT 启动
  文件；stage/backup/回滚纪律与 Windows `link_only` 相同（`link_driver.rs::link_elf`）。
- **缓存**：A09-ELF 层（`A09E`，schema `ac1040/a09-elf/v1`，carrier `mn-elf 1`）与 COFF
  层键空间隔离；恢复按头轴等价 + sha/len 绑定 + ELF 结构准入
  （`av::elf_admission::check_elf_relocatable`——COFF 字节进 ELF 槽按 magic 拒绝，反向亦然）。

## 2. OS 边界原语（1039 目录的 Linux 腿）

- **AV 宿主**（`av-core::platform_io::LinuxPlatformIo`）：stable `core::arch::asm!` 裸
  syscall（write/mmap/munmap/openat/close），`EINTR` 有界重试且每次重查取消；页大小取自
  本进程 auxv（裸 syscall 开读 `/proc/self/auxv`，OnceLock 缓存）——零 libc `syscall()`、
  零 `std::fs/std::io`、零 errno TLS。`virtual_free` 合同携带精确 mapped 长度
  （`munmap(base,len)` 无"整区域"形式；Win32 实现忽略该参保持原语义）。
- **区域来源**：匿名私有 RW `mmap`（fd=-1/offset=0/无 MAP_FIXED）与 `munmap`；
  粒度=页大小；账本/代际/借用/预算语义与 Windows 腿共享同一 ledger 代码。
- **AC shim**（`native::platform_io_linux::emit_platform_shim_elf`）：同一
  `mn_pio_state` 槽位布局与负错误码；OS 边界经 `mn_syscall*`；页大小读 `mn_pagesz`。

## 3. 内部探针缝（platform.probe/1，非公共 API）

- 动机：以普通 Auto 源见证裸 syscall 编组（第 4 参区分性：`openat` 创建 mode 落盘、
  errno 区间 `-4095..=-1` 原码分类），不向 guest 开放任意 syscall。
- 操作：`probe_openat`（仅 dirfd=`AT_FDCWD`(-100)）、`probe_write_fd`（fd>0）、
  `probe_close`（fd>2，永不关 std）。返回**裸结果**（正 fd/计数，或负 errno 原码）。
- 预检（AV dispatch 与 AC shim 双侧一致，含 flags==0 / mode<0 → `ERR_INVALID_VALUE`）：
  dirfd、路径界（≤4096、拒内嵌 NUL）、每次/累计字节预算。路径 NUL 终止只在 OS 边界。
- 边界：完整公共 File/path 合同归 973；本缝不注册公共 provider，不冻结 Storage。

## 4. 验收环境（原生 Linux x86-64）

- Linux 专项通过 [ACE Linux 原生专组](../auto-test-case/ace-linux-suite.md) 在独立 Aunix VM 验收。
  Windows 交叉构建调试产物并交付。VM 校验清单、源身份与目标 ABI 后用本地绝对路径直接执行。
- AC 目标是 freestanding 静态 ELF。实跑记录双流原始字节、退出/信号与单独受管的进程组清理。
  Windows PE twin 独立保留。
- AV 的静态 musl `mn-linux-av-runner` 执行同源 console ABC。宿主退出与 summary 的 guest 结果分别核对。
- 1040 的 Ubuntu-22.04/WSL2 回执保留历史来源。当前专组在 WSL 上于任何准备前拒绝。

## 5. 边界与未交项

- **普通语言直接 AC Linux 车道（PLAN-1181）**：`native/src/linux_lang.rs` 复用同一普通语言前端与 lowering
  （`compile_language` / `compile_escalating` + `lower_checked_auto_language`），支持通用语言与集合/动态值两条
  System V ELF64 臂（`emit_language_unit_elf_with`、`emit_language_wrapper_elf`、`emit_lang_error_shim_elf`、
  `collections_lower` `MnOsTarget::LinuxGnu`），并链接零 libc 的 Linux `no_std` 静态运行时
  （`text-runtime` 与 `collections-runtime` 经裸 `write`/`mmap`/`mprotect`/`madvise`/`munmap`/`exit_group`/
  `clock_gettime`/`openat` 实现，补齐 Linux LLVM 所需的 `bcmp` 与 `panic=abort` 下的 `rust_eh_personality` 桩）。
  产物经 `audit_elf_dependencies` 核验零 `PT_INTERP`/动态段/未解析符号；前端拒绝沿 `mn.source-diagnostic/1` 返回。
  当前首批已核实 `01_controls` 与 `02_basics` 全部 21 条活跃直接 AC 检查（15 通用 + 4 集合/语言错误 + 2 解析诊断）；
  `sched-runtime`（调度器语言路由）的 Linux 臂**尚未适配**，其适用模块（`17_async` 等）归后续批次。
- **普通语言直接 AC Linux 车道的闭包臂与运行期传输（PLAN-1251）**：`linux_lang.rs` 的 `build_module_elf` 按
  Windows 语言臂 `driver::run_arm` 的同一顺序选路——含闭包指令的模块走 `build_closures_elf`
  （`units_from_checked_with_platform`，`is_language`，链接 Linux `ace-collections-runtime`，复用 PLAN-1063
  标准库构建器已在 Linux 使用的 `closures_lower` ELF 单元与包装器），其余按集合/动态值或通用臂。集合臂与闭包臂
  安装语言 lane 的 nonce（条件同 `collections_driver.rs` 的 `use_lang_nonce`：`admit_lang_error_channel` 通过），
  因此 collections 运行时在 Linux 上会写出认证的 `MN-LANG-TRAP <nonce> <mn.trap.*>`，Dyn 入口走 `DynAuto`
  （标量出口不变，Str/List/Object 结果以 `MN-LANG-RESULT` 帧发布）。nonce 为 0 或通道未获准时行为与此前相同。
  多文件源经 `build_direct_ac_linux_project` 走与 Windows `mn-worker` 相同的 `request_language_project` 前门。
  本批在 Aunix 核实：集合臂 13 行、闭包臂 2 行（`av.parity.1122.legacy-neighbors`、`av.parity.1124.graft-local-names`）、
  通用臂 12 行与前端诊断 3 行；`sched-runtime` 的 Linux 臂仍未适配。
  已知未交：lowering 的适配器拒绝（如 `lower.entry`）在 Linux 构建器记为构建错误，而 Windows 父侧将其判为
  `typecheck/mn.unsupported.adapter` 诊断——`lang.02_basics_200_entry_missing` 因此在 Linux 为 `FAIL`，见
  [PLAN-1251](../../plans/archive/1251-ace-linux-language-numbers-text-data.md)。
  - **2026-12-07 PLAN-1258 已关闭 `D-1251-01`（SD-03）**：`linux_lang::adapter_error` 通过
    `source_diagnostics::source_diagnostic_for_adapter_error` 发射绑定源码 SHA-256 的
    `mn.source-diagnostic/1` 信封（`stage: "verify"` → 语料 `"typecheck"`，`code: "mn.unsupported.adapter"`），
    仅用于 `lower_checked_auto_language` 的适配器拒绝；非源码构建/链接/运行时库缺失错误仍保持 `Error`（不伪作诊断）。
    同时 `console::emit_lang_exit_shim_elf`（`mn_lang_exit_report`）与 `emit_language_wrapper_elf_with` /
    `emit_wrapper_elf_with_wide_exit` 为 `generic`、`collections`、`closures` 三臂提供认证 32 位 `MN-LANG-EXIT` 报告。
  - **2026-12-07 PLAN-1261 补齐 `.as`（`auto-script`）单文件方言转发（SD-02）**：`linux_lang::build_direct_ac_linux_with_path`、
    `examples/ace-linux-ac-lang.rs` 与 `scripts/prepare_ace_linux.py` 透传单文件 `virtual_path`（缺省回退 `"mn.at"`），
    使 `syntax: "auto-script"`（`*.as`）在直接 AC Linux 构建器中与 Windows `mn-worker` 一致走脚本方言与 `try/catch` 路径
    （`build_direct_ac_linux` 保持 `"mn.at"` 默认入口）。
  - **2026-12-07 PLAN-1263 对齐 `verify_mir` 诊断与 `Arm::Owned` lowering（SD-02）**：`linux_lang::build_module_elf`
    在 `lower_checked_*` 之后、三臂分发前调用共享 `verify_mir(&module)`，并将 `MirVerifyError::Invalid` 与
    `MnError::MirVerify` / `MnError::Source` 经 `sd::mn_error_from_mir_verify` 转为可校验的 `mn.source-diagnostic/1`
    （对齐 Windows `driver.rs:1258-1271`）；同时 `ac/mir-native-scalar-v1` 在 `driver::arm_of_domain` 为
    `Arm::Owned`（`Text` / `TextRecord`）时改走 `ace_lowering::lower_checked_owned`。
  - **2026-12-08 PLAN-1267 补齐 Linux `no_std` `ace-sched-runtime` 与 `sched` ELF 臂，关闭 `D-1181-01`（SD-02）**：
    `experimental/ace/crates/sched-runtime/src/lib.rs` 在 `#[cfg(all(target_os = "linux", target_arch = "x86_64"))]`
    下实现零 libc 裸 syscall 原语层（`SYS_MMAP`/`SYS_MUNMAP`、`FUTEX_WAIT_PRIVATE`/`FUTEX_WAKE_PRIVATE` `SrwLock`/`CondVar`、
    `SYS_CLONE` + `CLONE_CHILD_CLEARTID` 线程与 `WaitForSingleObject` 共享 futex join、`SYS_NANOSLEEP`、
    `SYS_GETTID` 键控 TLS 槽位及退出清理、`SYS_WRITE` stderr、`SYS_EXIT_GROUP`、`mn_sched_net_drain`）。
    `emit::emit_language_sched_unit_elf_with`、`sched::sched_callees_for_target`（按 `MnOsTarget::LinuxGnu`
    选择 `CallConv::SystemV`）、`sched::emit_sched_language_wrapper_elf`（导出 `START_SYMBOL` 并串联 `mn_sched_lang_nonce_set`、
    `mn_sched_lang_report`、`mn_sched_drain`、`mn_lang_exit_report` 与 `mn_exit`）与 `linux_lang::build_module_elf` /
    `build_generic_elf` 打通 `sched` 臂（连接 `libac_sched_runtime.a` 并通过零动态依赖审计）。
- console 车道 ELF 源含浮点 `%`（fmod CRT 引用）时链接失败关闭——不支持而非静默；
  完整跨平台 runtime/线程/信号/动态加载非本包目标。
- AV 宿主进程本身可为 musl/glibc 程序（依赖分账第③级）；guest 平台原语链零 libc。
- `os-linux` platform adapter 已入 provider 选择（AV/Native、Linux target 五记录）；
  macos 等仍 fail-closed `assembly.no-provider`。

## 3. 标准库级 Linux 原生平台补齐（PLAN-1063，2026-12-03）

- **AV 宿主（`av-core::platform_io::LinuxPlatformIo`）**：补齐 Linux `x86_64` 裸 syscall 实现，包括
  `FSYNC=74`、`attrs_by_open`（`S_IFLNK` + `0o222`）、`O_PATH` + `readlinkat /proc/self/fd` 规范化、
  `LinuxDirCursor`（`getdents64` `dir_next_w16`）、`env_overrides`、`file_publish_w16`、`file_{read,write}_some_deadline`、
  `io_stdin_read_some`、`proc_spawn_inner` + `reaped_pids` 缓存，以及非阻塞 TCP 套接字（`net_connect`、
  `net_{read,write}_some{,_deadline}`、`net_close`、`net_{listen,accept,local_port}`、`op_net_listener_close`）。
- **AC Direct 静态运行时（`collections-runtime::pio_linux` + `pio_linux_net` + `native::platform_io_linux`）**：
  `#![no_std]` Linux `x86_64` 裸 syscall 平台 I/O 与非阻塞 TCP 套接字实现（`KIND_SOCKET=6`、`KIND_LISTENER=7`）；
  `emit_platform_shim_elf_for_packages` 为包级静态 ELF64 导出 ledger 钩子，产物保持零 `PT_INTERP`/动态段。
- **A2R / A2PY 齐平**：补齐 `a2x-rust` `dir_fill_bytes` (`linux_dirent64`)、`env.get_bytes`、`a2x_net_tcp_write_some`
  及 `a2x-python` `net.tcp_{listen,local_port,accept,listener_close,write_some}` 等对齐。
- **诚实边界**：`ace-tls-stream-provider`（`cdylib`）与 `std.sqlite`（外库 `cdylib`）在 `x86_64-unknown-linux-musl`
  静态交叉目标下不可产 `cdylib`，保持具名 `NOT_RUN`。完整实跑台账见 [linux-validation](../stdlib/design/linux-validation.md)。

## 4. AV 宿主表与直接 AC x86-64 目标常量选择边界（PLAN-1382，2026-12-18）

- **单源不混用原则**：[av-core::platform_io](../../../crates/av-core/src/platform_io.rs) 同时承载两类常量表：
  1. `linux_sysno`（`WRITE=1`、`OPENAT=257`、`MMAP=9`、`MUNMAP=11`、`CLOSE=3`、`FORK=57`、`DUP2=33`、`POLL=7`、`FSTAT=5`、`WAIT4=61`）与 `linux_oflags`（`O_DIRECTORY=0o200000`）：**严格保持 x86-64 内核值**，由直接 AC 发射器 [crates/native/src/console.rs](../../../crates/native/src/console.rs)（`598/1388/1666`）及 [crates/native/src/platform_io_linux.rs](../../../crates/native/src/platform_io_linux.rs)（`24/342/562/638/992/1058/1092`）无条件消费；禁止随 Rust `cfg(target_arch = "aarch64")` 改写上述常量。
  2. `linux_sysno_aarch64` / `linux_oflags_aarch64` 与内部别名 `linux_host_sysno` / `linux_host_oflags`：由 `LinuxPlatformIo`、`linux_asm` 与 `linux_raw_write` 按 Rust 编译宿主选路，在 Spark ARM64 宿主启用 `svc #0` 原语且不污染直接 AC 的 x86-64 发射结果。
- **验证与交接**：`ace-spark-platform-io`（`plan1382_v01_arch_constants_and_x86_isolation`、`plan1382_v05_native_x86_constants_unchanged_on_aarch64_host`）证实 ARM64 宿主编译运行期间上述 x86 常量与 `ace_native::console::console_compile` 保持原值；直接 AC 经 `TargetDesc::linux_syscalls` 按显式目标取号，旧 `MnOsTarget` 仍为两值。

## 5. 三目标身份、显式描述与 AArch64 的识别边界（PLAN-1385，2026-12-19）

> PLAN-1385 建立目标身份与准入。PLAN-1390 在 Spark 交付 AArch64 控制台单元的可重定位对象。PLAN-1391 交付最小控制台静态 ELF，PLAN-1404 接入三种静态运行库。

- **显式描述**：[mn_target.rs](../../../crates/native/src/mn_target.rs) 的 `TargetDesc` 是直接 AC 的受检目标描述，只有两个构造入口——`TargetDesc::parse`（受检四段 `arch-vendor-os-env`）与 `TargetDesc::for_target`（旧目标的精确映射）。没有 `Default`、宿主构造或环境读取。`""`、`host`、`default`、`native`、`local`、截断的三元组、未知 CPU，以及已知 CPU 配未受检的 OS/环境（如 `x86_64-unknown-linux-musl`、`aarch64-pc-windows-msvc`、`aarch64-unknown-linux-gnu.2.42`）一律按原因拒绝（`mn.unsupported.target`），不补任何默认值。
- **旧接口**保留 `MnOsTarget` 的两个值。显式发射与包装使用 `TargetDesc`，按 OS 选退出符号，按目标选择 ISA、系统调用和静态库。
- **三目标身份**（任何一轴都不共享）：

| `TargetDesc` | triple | 私有 ABI（`abi_tag`） | 外部 C ABI | 运行时标签 | 对象 / 机器 | Cranelift 特性 |
|---|---|---|---|---|---|---|
| `WINDOWS_X86_64` | `x86_64-pc-windows-msvc` | `msvc-x64/priv-i32-bool-v1` | win64 | `trace=hir.test.trace.v1,trapexit=70` | COFF `0x8664` | `x86` |
| `LINUX_X86_64` | `x86_64-unknown-linux-gnu` | `sysv-x64/priv-i32-bool-v1` | sysv | `…,exit=exit_group-raw` | ELF `e_machine` 62 | `x86` |
| `LINUX_AARCH64` | `aarch64-unknown-linux-gnu` | `aapcs64/priv-i32-bool-v1` | aapcs64 | 与 `LINUX_X86_64` 相同，由 `target` 轴区分 | ELF `e_machine` 183 | `arm64` |

- **能力分级**。以 `TargetDesc::support()` 分别判断对象、可执行文件、运行库。ARM64 的 Objects、Executable、Runtime 均为 Delivered，范围见 §6～8。尚未交付的入口在产生文件前拒绝。

| 阶段 | 守卫 | 解除方 |
|---|---|---|
| `Objects` | `TargetDesc::isa_builder` → `emit::make_isa_for_target`，ELF 单元缓存先按目标三轴准入 | S3b（PLAN-1390 已交控制台单元） |
| `Executable` | `linux_support::emit_linux_support_object_for`、`console::console_native_build_elf_for_target`、`linux_lang::build_aarch64_scalar_probe` | S3c（PLAN-1391 已交） |
| `Runtime` | `TargetDesc::require_runtime_library`，受检语言、工程与包入口逐库验证，控制台按导入验证 Text | S3d（PLAN-1404 已交） |

- **已交付不等于处处准入**：上表 `Executable` 一行都是 Linux 门，经 `TargetDesc::require_linux_door` 允许两个 Linux 目标。普通语言和工程入口仍要求运行库准入，ARM64 不接受外部 provider 或附加归档。`WINDOWS_X86_64` 同样已交付，但它有自己的 PE 车道，递给任何 Linux 门都按名拒绝——请求不会被做成 Linux 产物。运行库准入同理：同为 x86-64 CPU，Linux 目标链接 ELF 机器 62，Windows 目标链接 COFF `0x8664`，互不接受对方的库。
- **拒绝的类别与内容**：能力拒绝 `mn.unsupported.target`（消息含 triple、阶段与交付路线）；后端未编入 `mn.unsupported.target-isa`（含 triple、特性名与阶段）；运行库机器不符 `mn.unsupported.target-runtime`（含成员名、成员机器与目标 triple）；ELF 单元缓存 lane `mn.admit.target`。任何拒绝都不回退到另一架构、宿主或默认 ISA；受检入口被拒时不编译、不暂存、不写输出，也不覆盖已有的上一份产物。旧枚举入口 `emit::make_isa_for` 对两个已交付目标行为不变，只在构建缺后端时把原先的 `mn.infra` 诊断改为 `mn.unsupported.target-isa`。
- **后端可用性**。Linux aarch64 上的 `ace-native` 对 Cranelift 0.126.2 显式启用 arm64、x86。其余环境维持原依赖选择。按目标描述查找 ISA，缺后端时报告目标和特性，禁止回退到宿主。
- **运行库准入**：静态库按 `ar` 成员检查对象码——ELF 成员读 `e_machine`（偏移 18），COFF 成员读机器字（导入成员在偏移 6），非对象成员（符号索引、长名表、Rust 元数据）跳过。出现另一种机器的成员、另一种文件格式的成员，或整库没有对象码，都在使用前拒绝。
- **旧合同不变**：两个旧目标的 triple、私有 ABI、运行时标签、调用约定、入口与退出符号、ISA 门（`opt_level=none`、`is_pic=false`）与真实对象均不变；`CoffMeta::for_unit_elf` 就是 `LINUX_X86_64` 的 ELF 单元 meta。基线修订（PLAN-1385 之前）写入 A09E 的单元，在新代码下恢复键逐分量相等、内容摘要相等。
- **COFF 恢复边界（PLAN-1417）**。[coff_admission](../../../crates/av/src/coff_admission.rs) 的 `check_coff_relocatable` 读取 AMD64 可重定位对象时，若 `PointerToRawData = 0` 且内容标志只有 `IMAGE_SCN_CNT_UNINITIALIZED_DATA`，允许发射器在 `SizeOfRawData` 记录分配大小。节名不参与判定。有文件数据指针或混合内容标志时，非空原始数据窗口仍须落在节表之后、对象末尾以内。同节重定位和符号、字符串表仍按原规则检查。真实 console 单元的 64 KiB `.bss` 经 A09 直接写入、重开可恢复。生产 console 仍不缓存单元。ELF 的 `SHT_NOBITS` 规则不变。

## 6. ARM64 控制台单元对象（PLAN-1390）

经 `console_compile`、`console_authorize`、`split_units` 后调用 [emit_console_unit_elf_for_target](../../../crates/native/src/emit.rs)。第一个参数为 `TargetDesc::LINUX_AARCH64`，第二个为受检单元。旧 `emit_console_unit_elf` 固定 x86-64。显式 ELF 入口拒绝 Windows 目标。

- 请求的 ISA 决定函数、导入及控制台签名。ARM64 的 Cranelift 调用约定为 SystemV，私有载体标识为 `aapcs64/priv-i32-bool-v1`。不由此推导通用 FFI 或完整运行时可用。
- 输出为 ELF64、小端、ET_REL、机器号 183。保持 `opt=none,pic=false,cpu=baseline`。锁定的对象后端不支持近数据引用所需的 ADR_PREL_PG_HI21，ARM64 将数据地址交远引用编码，当前样本用 LDR 与内嵌 ABS64 地址，跨单元调用经 BLR。8 字节文字池按 4 字节指令边界定位。
- [Spark 专测](../../../crates/native/tests/spark_object_1390.rs) 从源码验证 42/43、跨单元 helper 和控制台输入。设置 `M35_OBJECT_OUT` 时生成五份对象与独立索引。[Spark 实链专测](../../../crates/native/tests/spark_elf_1391.rs) 另核启动及真实进程。

## 7. ARM64 启动与最小静态 ELF（PLAN-1391）

[支持对象](../../../crates/native/src/linux_support.rs) 的 ARM64 分支生成小端 ELF64 ET_REL。入口保留内核 SP，核 16 字节对齐，从 argc 跨过 argv，读完 envp 再按 64 位键值对找 AT_PAGESZ。只接受 4096、16384、65536，原值写入八字节 BSS 槽 `mn_pagesz`。缺项、非法页值和意外返回走 70。对 `ac_start` 的 BL 用 CALL26，对槽地址的文字池用 ABS64，addend 均为 0。正常退出由 wrapper 调用 `mn_exit` 完成。

`mn_syscall1..6` 将 AAPCS64 的首参号送 x8，后续参数顺序移入 x0..x5，svc 后返回原始 x0，保留负 errno。write=64、exit_group=94。入口与桩不要求 CRT。已验系统为 Spark 原生 4096 字节页，其他页大小仅有静态或合成栈证据。

[link_aarch64_elf](../../../crates/native/src/link_driver.rs) 在暂存前逐件验证 EM_AARCH64 与重定位，该无库入口拒绝运行库导入。带库链接另见 §8。Linux 的 `ACE_LINUX_ELF_LINKER` 必须是 GNU 风格可执行文件的绝对路径，例如工具链的 `gcc-ld/ld.lld`。使用 `--entry=_start -static`，无重复定义豁免。先审计临时产物，再成对发布文件与收据，失败时保留旧件或报告残留。收据含输入 blake3、目标、参数、版本、入口、页大小与产物 blake3。

[audit_elf_for_target](../../../crates/native/src/platform_io_linux.rs) 验证目标、ET_EXEC、LOAD 范围与对齐、可执行文件区内的 _start，拒绝 PT_INTERP、PT_DYNAMIC 与 ARM 未定义导入。旧 `elf64_x86_64_exec` 只表示机器号 62。Spark 的 [run_aarch64_elf](../../../crates/native/src/linux_exec.rs) 复核本机页大小与链接时摘要，封存同一份字节到 memfd，通过文件描述符和受限进程树执行。依赖可执行 memfd 与 procfs。执行预算、双流上限、信号分类与定向回收沿用 Linux runner。

运行范围和协议见[控制台规范](source-console-output.md)与[交付记录](../../plans/archive/1391-m35-ac-aarch64-startup-and-elf.md)。

## 8. ARM64 直接 AC 运行库（PLAN-1404）

在 [Linux 构建入口](../../../crates/native/src/linux_lang.rs) 显式传 `TargetDesc::LINUX_AARCH64`。单文件用 `build_direct_ac_linux_for_target`，工程用 `build_direct_ac_linux_project_for_target`，已检查的 Linux 标准库包用 `build_stdlib_ac_linux_for_target`，并提供原能力授权。旧 Linux 入口仍默认 x86-64。源码拒绝、运行库拒绝和真实进程结果分别处理。

| 路径 | 静态库和实测边界 |
|---|---|
| 控制台与通用函数 | [Text](../../../crates/text-runtime/src/lib.rs) 提供 UTF-8 标量、克隆与释放、比较、字符访问。控制台根据实际未定义导入决定是否使用库。 |
| 集合、闭包与系统包 | [Collections](../../../crates/collections-runtime/src/lib.rs) 内嵌 Text。按页提交 arena 与节点位图。集合摘要分别报告活动节点、字节、释放数、arena 和文本元数据。包路径链接带资源表的 [平台 shim](../../../crates/native/src/platform_io_linux.rs) 和真实系统原语。控制台探针只覆盖平台基础操作，SYS973 扩展仍按原协议返回不支持。 |
| 任务与错误 | [Scheduler](../../../crates/sched-runtime/src/lib.rs) 内嵌 Text。任务通过单元内入口、Linux clone 与 futex 同步，线程退出清除 TID 后回收栈。正常退出检查 drain 余量。未捕获语言错误使用 73 和请求 nonce 尾行，工作线程保留 sched 前缀。集合错误在尾行前可有资源摘要。不得只凭退出码认定错误类型。 |

每个静态 ELF 只选择一份运行库。以 `--profile runtime-dev --target aarch64-unknown-linux-gnu` 显式制备 `ace-text-runtime`、`ace-collections-runtime` 和 `ace-sched-runtime`，不在测试中隐式编译。入口在 `mn_pagesz` 后保存 auxv 基址，`getauxval` 按键查找供编译器内建函数使用。ARM64 线程栈按 16 字节对齐，clone 参数依次是 flags、SP、parent_tid、TLS、child_tid。[系统调用表](../../../crates/collections-runtime/src/linux_uapi.rs) 按架构区分，例如 ARM64 使用 ppoll、dup3 和 clone，stat 的 mode、size、mtime 秒位于 16、48、88。

[链接器](../../../crates/native/src/link_driver.rs) 核实际 ARM ELF 单元、运行库 ar 成员和所需的 ac_rt_、mn_coll_、mn_sched_ 函数定义，暂存同一份库快照并记 blake3。带库时开启节回收，保持无动态依赖与重复定义检查。Rust 进程内可将 `LinuxAcBuildOutcome::Ready { link: Some(link), .. }` 交 `run_aarch64_elf`。链接身份不写入旧 worker JSON，不能凭一个可变路径或收据重新构造。

见[可复建样本](../../../crates/native/tests/spark_runtime_1404.rs)。这些入口不签收外部库、POSIX 异步、整套标准库、AAC 自举或跨架构实机执行。每个目标按独立 ABI 验收。

<a id="plan-1479-arm64-zero-crt-async-link"></a>
## 9. ARM64 直接 AC 零 CRT 异步静态链接与运行库准入（PLAN-1479，2026-12-26）

采用 PLAN-1471 路线 A，在 Spark Linux ARM64（`aarch64-unknown-linux-gnu`）上打通受检 Auto 直接 AC 异步静态 ELF 实链，同时保持零 CRT、既有同步路径与宿主 POSIX 对照互不干扰：

- **车道选择与运行库唯一解析（`linux_lang.rs` + `link_driver.rs`）**：`linux_lang.rs` 显式区分同步、异步（`r.async_completion`）与调度车道，异步车道选取已核准的 `libace_collections_runtime.a` 及显式 `extra_libs`（静态 C/Rust 外部归档）；`link_driver.rs` 强制所有运行库导入（`ac_rt_*`、`mn_coll_*`、`ace_async_port_*`、`ace_foreign_fail` 等）仅由主运行库归档解析，拒绝外部归档冒充运行库（`refusing runtime impersonation`）、拒绝错机器 `EM_X86_64` 成员、拒绝主运行库缺端口定义或含可达 POSIX/libc 导入，并以具名错误拒绝依赖 `pthread_*` 的静态外部提供方（静态提供方须 `-fno-stack-protector` 且零 libc/pthread 依赖；依赖 pthread 的提供方保持既有 AV/宿主路径）。所有拒绝均保留原先已发布 ELF（复跑返回 `7`）不覆写。
- **失败出口与零 CRT 审计**：`crates/collections-runtime/src/lib.rs` 为 ARM64 提供非返回失败出口 `ace_foreign_fail(status: i32) -> !`（与 `lower.rs::foreign_failure_on` 对齐），经裸 `SYS_WRITE` 输出 `foreign.status=<i32>\n` 并调用 `exit_group(70)`（`in-process` 模式走 `brk #0`），绝不返回成功分支。`readelf -hW -lW -dW` 核验全部实链 ELF64 AArch64 均无 `PT_INTERP` 且无动态段（0 `DT_NEEDED`），`nm -u` 确认 `libace_collections_runtime.a` 零 POSIX/pthread 导入。
- **范围与交接**：本案证明直接 AC 零 CRT 异步实链（`twice(18,2.5)=45`、`twice(20,2.5)=50`、受控提交后门闩 `256 -> 255 -> 999 -> 256` 及拒绝提交 `-7` 退出 `70`）；Auto 语言级 `CancelScope` 有限等待与取消交 PLAN-1480，`D-1405-01` 在本案保持 `OPEN`。
