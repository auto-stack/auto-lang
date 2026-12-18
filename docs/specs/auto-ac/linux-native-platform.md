# auto-ac Linux x64 原生平台：ELF 启动、直接系统调用与 OS 区域来源（PLAN-1040）

> Status: active（2026-11-14 PLAN-1040 交付）。同一普通 Auto 源经共享前门/MIR 可在
> Linux x86-64 生成静态 ELF（自有入口 + 直接内核调用）并在真实 Linux 内核环境执行；
> Windows 原生路径与合同不变。本稿为当前事实与约束的规范源，验收环境证据见
> 归档 PLAN-1040。

## 1. 交付面（终态）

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
  2. `linux_sysno_aarch64` / `linux_oflags_aarch64` 与内部别名 `linux_host_sysno` / `linux_host_oflags`：仅由 `LinuxPlatformIo`、`linux_asm` 与 `linux_raw_write` 按 Rust 编译宿主选路，在 Spark ARM64 宿主启用 `svc #0` 原语且不污染直接 AC 的 x86-64 发射结果。
- **验证与交接**：`ace-spark-platform-io`（`plan1382_v01_arch_constants_and_x86_isolation`、`plan1382_v05_native_x86_constants_unchanged_on_aarch64_host`）证实 ARM64 宿主编译运行期间上述 x86 常量与 `ace_native::console::console_compile` 保持原值；直接 AC 的 `MnOsTarget` 扩展与 AArch64 发射实现归 `PLAN-1385` 及后续 S3b～S3e 路线。
