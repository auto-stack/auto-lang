---
plan_id: PLAN-1391
status: archived
feature_name: M3.5 S3c · AC Native AArch64 启动、ELF 链接与控制台实跑
author: [Codex]
created_at: 2026-12-18
updated_at: 2026-12-20
plan_revision: 3
supersedes_spec_components: [docs/specs/auto-ac/linux-native-platform.md, docs/specs/auto-ac/source-console-output.md]
new_spec_components: []
touched_goals: []
affects: [auto-ac, auto-test-case]
current_step: 7
total_steps: 7
---

# [PLAN-1391] M3.5 S3c · AC Native AArch64 启动、ELF 链接与控制台实跑

## 0. 变更摘要

**2026-12-20 · 交付**　[报告](../../reports/plan-1391.md) · [复审](../../reviews/plan-1391.md)。Spark 最小控制台和标量观察已签。§4～5 的调查和预案保留基面语境，实际实现、首败与交接见 §9。

**r3 · Spark 本地验收。** 接 1390 对象，在 Spark 实跑启动、退出、恢复和拒绝路径。 x86 生成、结构和错件测试在本机保留，旧 ELF 实际运行交 [OS-102](../../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md) V-09。无需逐案启动来宾。按[交接模板](../../guides/m35-spark-execution.md#w-handoff)在 §9 登记至 [W2 · 1400](../1400-m35-windows-native-abi-acceptance.md)。本案复审核 Linux 实测、反控和登记完整性。普通 Windows 待验不阻塞本案合入归档，不得标成 Windows 通过。确认影响交付的回归先修复。

**主开发机为 DGX Spark（Linux AArch64）。** 将 1390 的受检 AArch64 函数对象链接为可原生执行的静态 ELF，完成最小启动、控制台、页大小、退出和失败恢复。与 UI 两案并行。直接 AC 的第一份可执行成果以真实 Spark 进程为准。

## 1. 目标

同源 Hello、双流、非零、宽退出及陷阱均经实际 AC 代码生成、目标链接、静态准入和本机运行。确认程序实际入口、内核栈与资源终态。交 S3d 可复用的支持对象接口。完整文本、集合、调度和产品 UI 不在此案扩面。

## 2. 架构方案

在受检 console 路径复用 1385 的目标描述和 1390 的对象接口，新增按架构选择的启动与系统调用支持。保持原 x86-64 支持对象字节语义。链接器与目标架构独立选择，执行前再次验证实际文件，失败后旧良品可用。

## 3. 技术栈

Rust、Cranelift、ELF64、AArch64、GNU 风格 LLD、readelf、反汇编与进程级观测。 在 Spark 原生检出实施和调试。Windows 只做适用的 Win64 控制、跨机协调与主检出簿记。OS-102 在集中窗口接 x86-64 回归。禁止在 Windows 或 WSL 运行 Linux 专项。

## 4. 需求分析与背景调查

依据 [v0.6 路线](../../roadmap-v0.6.md#v06-m35)、[Design 83](../../design/83-spark-native-linux-and-arm64.md#ac-native)、[S3c 排期](../../design/strategy/v06-m35-delivery-roadmap.md#s3c)、[规范总览](../../specs/overview.md)和[1390](1390-m35-ac-aarch64-object-emission.md)、[Linux 平台](../../specs/auto-ac/linux-native-platform.md)、[控制台](../../specs/auto-ac/source-console-output.md)、[AAPCS64](https://github.com/ARM-software/abi-aa/blob/main/aapcs64/aapcs64.rst)和[Arm ELF](https://github.com/ARM-software/abi-aa/blob/main/aaelf64/aaelf64.rst)。规划依据包括 Windows 的 auto-lang `72fde995d3`、auto-ui `e9ac403a`，另核 Spark 已推的语言仓 `2f8369116f` 和 UI 仓 `8578ada3`。两端尚未在本轮合并。启动前按[第二批交接](../../guides/m35-spark-execution.md#batch2)核实际采用提交、特性、锁及前置材料，按内容处理差异。

[linux_support.rs](../../../crates/native/src/linux_support.rs) 的 `assemble_start`、`assemble_syscall_n`、`assemble_exit`、`emit_linux_support_object` 生成 x86-64 机器码和 R_X86_64 重定位。[console.rs](../../../crates/native/src/console.rs) 组装单元、支持对象、shim 和 wrapper，部分路径引用 x86 WRITE。`platform_io_linux.rs` 的 `audit_elf_dependencies` 使用机器号 62。`tests/linux.rs` 仅为 Linux x86-64 编译，ARM 上的零发现不能证明完成。

**接手与并行**　T-01 可提前查链接器、现有退出约定和测试样本。正式发射接 1385、1390 的采用版本。复用 Spark 1382 的目标号表核查结果与页大小对照。1390 完成前不并改 emit、缓存与 Cargo 注册；本案先在独立夹具验证布局。与 1377 保持旧 Linux 验收包兼容。 用户已批准制定计划，分派实施后只在 auto-lang 专树修改本案范围。跨仓只读核验，确需外仓改动时把复现、调用方、修复要求和复验条件交相应负责人。按[写入分工](../../design/strategy/v06-m35-delivery-roadmap.md#writers)协调。

## 5. 详细设计

### 5.1 目标支持对象

- 核对 1390 的真实对象、未定义符号和 ABI。按架构拆分支持对象生成，旧 x86 路径保留独立正控。ARM 分支生成 ELF64 小端 AArch64 对象，显式登记 `_start`、`ac_start`、`mn_pagesz`、`mn_syscall1..6`、`mn_exit` 的导入导出与对齐。按实际指令核目标重定位和 addend。禁止直接沿用 x86 位移、补丁偏移或机器号。
- 在改动 SP 前保留内核入口栈位置，按目标字长遍历 argc、argv、环境和 auxv。只核计数与受控样本，不记录完整环境。读 AT_PAGESZ，写入 `mn_pagesz`。缺失或损坏在受控夹具明确拒绝，不能用常量掩盖。核公共调用边界的 SP 16 字节对齐、返回地址和被调用者保存寄存器。用已授权的辅助入口读取实际槽值，与 `getconf PAGESIZE` 比对。不要把 AV 自读 auxv 当作 AC 观察。
- 查目标系统头文件并对照 1382 号表。按调用约定把内部函数参数送入目标系统调用入口，保留原始返回和错误区间。先核 stdout/stderr 的 write 与退出，再用受控样本覆盖第四参数及六参数到达、错误返回和收尾。只测试本案临时资源。正常 main 返回由 wrapper 处理，意外返回和真实陷阱保留原 70 约定。

### 5.2 从同一目标描述到执行

1. 追 [console_native_build_elf](../../../crates/native/src/console.rs) 的 `emit_console_shim_elf`、`emit_console_wrapper_elf`、单元发射、可选 platform shim 和 runtime。所有实际采用的对象须来自同一目标。首批允许无需额外运行库的最小受检输出。涉及只为 x86 准备的 `ACE_LINUX_TEXT_OBJECT` 或其他未移植运行库时，在链接前具名拒绝，交 S3d。不得静默删除业务指令或降为解释执行。
2. [link_driver.rs](../../../crates/native/src/link_driver.rs) 的 `link_elf_with_libs_opts` 在 Linux 读取 `ACE_LINUX_ELF_LINKER` 的绝对路径。原环境覆盖分支按 GNU 风格调用，不能把未指定风格的通用 rust-lld 当作 ld.lld。记录实际参数、版本、所有输入摘要、入口和产物。拒绝相对路径、错误机器、未定义符号和不兼容支持库。沿用输出预算、截止、临时目录、备份及失败回滚，禁止放宽重复符号规则。
3. 在 [platform_io_linux.rs](../../../crates/native/src/platform_io_linux.rs) 的现有审计旁补目标感知检查，保持旧 `elf64_x86_64_exec` 字段原义。核 ET_EXEC、EM_AARCH64、入口落在可执行段、加载段范围、实际页大小兼容、无解释器、无动态依赖、无未解析导入。只对通过检查的文件用 [linux_exec.rs](../../../crates/native/src/linux_exec.rs) 的 `run_elf_console_lane` 或 `run_linux_argv` 运行。绑定被验文件与实际启动路径，错件零启动。
4. 先只为该最小可执行范围解除 1385 的未实现拒绝。保持其它语言入口和 AC 桌面边界。出错时区分前端、对象、链接、准入、执行、信号和清理，不能将编译器错误算作负向链接成功。

### 5.3 业务、宽退出与恢复

复用 [1040](../../../crates/native/tests/cases/linux_elf_1040.rs) 的 `elf01_linux_elf_real_run_bytes_and_exit` 字节预期、`elf04_undefined_external_symbol_link_red_control` 与 `elf06_linux_deadline_targeted_cleanup` 的方法。保留原 x86 专组。拟新增 `crates/native/tests/spark_elf_1391.rs`，按 `autotests = false` 显式注册。设 `M35_ELF_OUT` 时导出本轮最小 Hello、支持对象、入口及构建摘要供独立检查。

核 [linux_lang.rs](../../../crates/native/src/linux_lang.rs) 和 `emit_lang_exit_shim_elf` 的原宽退出协议，选择可到达的受检标量入口。以 1 与 257 等低位相同的返回值判别完整 i32 报告。若某入口只提供 OS 状态，明确区分，必须另经真实宽退出报告路径验证。对缺报告、错误 nonce、伪造普通输出和真实陷阱分别判定。不能通过读取已知输入替代运行结果。失败轮隔离并证明上一版 Hello 仍可重跑。

**下游交接**　给 S3d、S3e、S4c 交目标启动接口、运行方法、原始退出与清理结果、可用范围和仍具名拒绝的库。保留 1377 原 x86 判据。 采用后同步[本案排期](../../design/strategy/v06-m35-delivery-roadmap.md#s3c)的实际版本、状态与归档入口。

### 规范增量

以下为拟沉淀内容，review 按实际交付核定前置元数据。没有合同变化时在 §9 写原因。保留原平台已有约束。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/linux-native-platform.md` | x86 支持对象和执行审计 → 独立 ARM 启动及静态 ELF 验证 | 保证两种 ISA 各自可核 | AC-01、AC-03 |
| SD-02 | modify | `docs/specs/auto-ac/source-console-output.md` | 增加 AArch64 最小控制台双流、退出与限制 | 分清 OS 状态与语言结果 | AC-02、AC-03 |

## 6. 测试设计

**执行记录见 §9。** 现有前置结果只证明已签范围。work 核同源正反控，review 独立抽查，merge 在冻结提交验证受影响并集。按机器和路径分别列发现、执行、忽略、未执行、首败、重放与耗时，不用进程退出码代替业务结果。

| ID | 输入和路径 | 可独立判断的结果 | 验收 |
|---|---|---|---|
| V-01 | 1390 单元和本案支持对象、故意混入 x86 对象 | 符号与重定位闭合，错误输入链接前被识别 | AC-01 |
| V-02 | 入口栈、实际 auxv、页大小与缺页项夹具 | 真实槽值等于本机 P，栈与调用约定正确，错误不能被硬编码掩盖 | AC-01 |
| V-03 | 原 Hello 与 1040 双流、受控系统调用参数 | 真实进程 Hello 后一个 LF、空 stderr、退出 0。双流按原例含 NUL 逐字节一致，退出 42 | AC-02 |
| V-04 | 1、257、真实陷阱和无效报告 | 完整返回可区分，70 的来源可证，假报告不能判成功 | AC-02 |
| V-05 | 错误链接器、缺符号、错 ELF、动态依赖和超时 | 分层拒绝，旧产物可重开，超时仅回收目标与本案子进程 | AC-03 |
| V-06 | 同源 x86 ELF、Windows 样本登记、未接运行时样本 | 本机核旧 ELF 结构，交 OS-102 验旧 ABI、入口和结果，未支持范围具名拒绝。将早退、双流和恢复对照交 W2 | AC-03 |

### 操作顺序

在 auto-lang 本案专树根、原生 Spark Bash 中按[指南 §1](../../guides/m35-spark-execution.md)设 `PLAN_NO=1391`、登记的 `M35_SCOPE` 与全新 `RUN_ID`，初始化 `P` 和 `run_m35`。先读 §4 核条件。下列标为拟增的入口仅在相应任务实现后使用。入口名字有变时同步实际命令。一次运行一份输出。

```bash
export ACE_LINUX_ELF_LINKER="$(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
run_m35 rev git rev-parse HEAD
run_m35 pages getconf PAGESIZE
run_m35 paths rg -n 'emit_linux_support_object|emit_console_unit_elf|mn_pagesz|audit_elf_dependencies|ACE_LINUX_ELF_LINKER' crates/native/src
test -x "$ACE_LINUX_ELF_LINKER"
run_m35 linker "$ACE_LINUX_ELF_LINKER" --version
run_m35 objects cargo test --locked -p ace-native --test spark_object_1390 -- --nocapture
```

最后一条接 1390，若实际目标名已调整按交接核实。T-02～T-04 后执行。先由专测内部完成静态检查和实际业务断言，再对导出的同一字节独立复核。额外手工重放前须确认摘要与静态准入。

```bash
export M35_ABI_DIR="$P" TMPDIR="$P/tmp"
mkdir "$TMPDIR"
run_m35 abi as -o "$P/abi.o" crates/native/tests/cases/spark_abi_1391.s
run_m35 synthetic as --defsym synthetic=1 -o "$P/synthetic.o" crates/native/tests/cases/spark_abi_1391.s
run_m35 prep cargo test --locked -p ace-native --test spark_elf_1391 --no-run
run_m35 list cargo test --locked -p ace-native --test spark_elf_1391 -- --list
run_m35 verify env M35_ELF_OUT="$P/proof" cargo test --locked -p ace-native --test spark_elf_1391 -- --include-ignored --test-threads=1 --nocapture
run_m35 support readelf -hW -sW -rW "$P/proof/support.o"
run_m35 image readelf -hW -lW -dW -sW "$P/proof/hello.elf"
run_m35 start objdump -dr "$P/proof/hello.elf"
run_m35 digest sha256sum "$P/proof/hello.elf"
```

恢复与反控均用独立副本，检查实际收尾及所有退出路径。保留原工具身份。W2 在 Windows 按影响集中核 `ace-native`、`case-ac-language-parity`，x86 ELF 的 1040 路径由 OS-102 验证，1377 旧证据须有等价依据。

按[指南 §2](../../guides/m35-spark-execution.md#groups)核实际适用组。保持 ace-linux 的原 x86-64 边界。若需新增 Spark 固定组，先与当前驱动负责人对接并证明实际发现。 与 1380 性能计量及其他大编译错峰，不把完整压力套件加入每案。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、V-02 真实支持对象、入口、页大小和 ABI 可独立观察。 |
| AC-02 | work | V-03、V-04 原生直接 AC 完成字节级、完整退出和陷阱验证。 |
| AC-03 | work | V-05、06 真实失败不破坏旧版，Linux 目标和未支持项边界保持，W2 和 OS-102 已登记。 |
| AC-04 | review | 独立复核一次启动反汇编、同低位退出对、真实链接负控和回收，排除替代后端。 |
| AC-05 | merge | 冻结后 ARM64 实跑、旧 ELF 结构与拒绝、W2 及 OS-102 登记及 S3d 交接齐全，未扩签完整语言能力。 |

## 8. 执行步骤

一案一树，预定 `plan-1391-dev`。在 Spark 使用已关联的本案分组专树，沿用实际同级依赖和原生路径。Windows 分组映射为 `D:/autostack/.wt/lang-1391/auto-lang`，不另建并写的第二份实现。主检出维护计划。登记 `D:/autostack/plan-artifacts/plan-1391/` 和 Spark 本案材料目录，分仓、机器与轮次留存。禁止在树内建立链接。任务系统沿用下列 ID。

- [✅] T-01 · work · 先查目标提交、链接器和 1040 控制，列支持对象符号、页大小和退出预期，准备 V-01、V-02、AC-01。
- [✅] T-02 · work · 接 T-01、1390。实现启动和最小系统调用，注册独立目标，核 V-01、V-02 对象及入口部分。
- [✅] T-03 · work · 接 T-02。接目标 console 发射、链接和执行前审计，跑 V-01～V-03，核 AC-01 与 Hello、双流。
- [✅] T-04 · work · 接 T-03。验证宽退出、错误报告和陷阱，完成 V-04、AC-02。
- [✅] T-05 · work · 接 T-04。故障注入、旧产物恢复、超时回收与旧 ELF 结构核查，交 OS-102 重放，登记 W2 平台检查，完成 V-05、V-06、AC-03。
- [✅] T-06 · review · 接 T-01～T-05。独立核对 AC-01～AC-04、实际入口与消费者、负控、未验项、警告和 SD-01、SD-02，失败退回相应工作项，补 §9 记录。
- [✅] T-07 · merge · 接 T-06，按 AC-05 在冻结版本核验证并集、主线身份与交接，沉淀规范，更新链接、归档并核两端材料和工作树守卫。按本仓批量台账查覆盖和到期条件。

## 9. 复审记录

2026-12-18 · stage: new · PLAN-1391 r1 · outcome: pass · next: work（先核 GNU 链接器与 1390 交接字段）。用户批准 M3.5 第二批四案。规划依据见 §4 及 Design 83 r4。本轮只核文档、入口与依赖，没有执行产品测试或签收前置以外的结果。后续按 T/V/AC 记录采用提交、原始命令、退出、关键观测、未验和下一步。

2026-12-19 · stage: new · PLAN-1391 r2 · outcome: pass · next: work（按 §8 首个未完成项继续）。用户批准集中验收。保留 1390 真实对象、Spark 启动和 Aunix 旧 ELF 对照，Windows 启动、返回与原生恢复交 W2。 此修订取代旧记录中等待普通 Windows 回执的条件，原有实测、首败和回执请求保留，不代勾任何步骤。合入前在此记录来源提交、影响面、检查名、目标、独立预期、回退及接收计划 [W2 · 1400](../1400-m35-windows-native-abi-acceptance.md)。

2026-12-19 · stage: new · PLAN-1391 r3 · outcome: pass · next: work / T-01，T-02 先核 1390。按用户批准的 M3.5 路线 r16 修订。Spark 核对象、启动或缓存的本机义务。旧 x64 运行转 OS-102，W2 保留 Win64。旧回执仅在输入等价时复用。 保留原状态、已验范围与历史记录。此处只评审计划，不计产品实测。

### 2026-12-19 · stage: work · r3 · T-01

已分派，主检出单写本案计划。专树 ~/.codex/worktrees/lang-1391/auto-lang，plan-1391-dev，基线 6fa63e219dfdfcbc88a9a9011cb82c95f01eddeb 含 1385 的 81f8488cfb 和 1390 的 993cb35f22。auto-down 同组 detached 48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9。Cargo.lock SHA256 f5eecabe5c8764389f3123f00075d90bfb179ea9ad05818eb841aaf3ba2024c1。登记 ~/autostack/plan-artifacts/plan-1391/auto-lang，1398 独立负责 AV FFI。

Ubuntu 24.04.3 NVIDIA_DGX_Spark，rustc 1.100.1 aarch64-unknown-linux-gnu，getconf PAGESIZE=4096。ACE_LINUX_ELF_LINKER 采用 $(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld，--version 返回 GNU 兼容 LLD 23.1.5，SHA256 d15019606d781d75db51731b8cd24e44146f4d61d03f3cb2e4a06ec95322bcbd。核 asm-generic/unistd.h 与 1382 号表，openat/close/write/exit_group/munmap/mmap=56/57/64/94/215/222。GNU as 和 objdump -dr 独立对照入口。_start 调 ac_start，mn_pagesz 八字节槽，mn_syscall1..6 传 x8 及 x0..5，mn_exit 终止。1040 elf01 两次 LF、内嵌 NUL 与 42，elf04 真缺符号，elf06 目标树消失且邻居存活。1258 正常 1 无报告，257 须匹配 nonce、00000101 和 OS 1，真陷阱另核 70。

### 2026-12-20 · stage: work · T-02 · V-01、V-02 对象部分

1390 基线 --no-run 37.450s，M35_OBJECT_OUT 下 cargo test --locked -p ace-native --test spark_object_1390 -- --nocapture 1.002s，5/5 通过，测试 0.87s。caller.o SHA256 07d81a8b7979aec22f20003de3bb0bd3c1b6a618c080cbda12e99ac810798bb3 同归档。readelf 核 Hello 的 0x10/24/5c/84 ABS64 均 +0，含 mn_console_write、mn_exit。冷编译因 1398、UI-277 错峰，从 23:55:25 左右至 23:57:25，非测试耗时。

86748c4ad 对象与注册。支持对象定向制备 10.212s，测试 0.138s，1/1。UI 冷构建期间先等待两个 50s 窗口，定向增量限制 2 jobs。readelf -rsW、objdump -dr 核唯一导入 ac_start，0x58 BL 的 CALL26、0x70 地址槽 ABS64 均 +0，八字节 BSS，_start、mn_exit 与六桩。实跑接 T-03。

### 2026-12-20 · stage: work · T-03 · V-01～03，AC-01

03d3b298f。在 Spark 启用锁内 rustix 1.1.5 的 fs/param，Cargo.lock SHA256 2a6e07d0255d7e11b685dd6016a8484f3cd8c5f5517281eccac931aee30c6fd6。运行器以链接时 blake3 和实际页大小复核后只执行封存 memfd，保留 argv 预算和整树回收。制备首败 15.278s 因 PE 模板误插 details，恢复 PE 后 14.686s，hello_and_1040_streams 0.394s（执行 0.26s）通过。Hello 入口 0x210248，三 LOAD 对齐 65536，单元 blake3 14c63a522c426b359b994653a8ecaad1964cc502b81f171a2a8c3356dce9fa47 与 1390 同，单 LF、stderr 空、0。原 1040 双流含 NUL、42，helper(14) 跨单元 42。

GNU as 显式制备观察对象，stack_pages_syscalls_and_return 制备 2.857s、命令 0.261s，执行 0.11s。od -An -tu8 pages.bin=4096 与 getconf 相同。pread64 的第四参 P+1 读 B，mmap 第六参 P 读 A，munmap 与 close 返回 0，再 close 返回 -9。SP 及保存寄存器见夹具，正常观察后 ret 进 70。合成栈缺项、123 均无输出且 70，16384 实读原值。格式化局部差异时 TargetDesc 导入漏移，制备 0.897s 红，补回后 9.032s，wrong_machine_before_staging 0.137s 通过，混入 x86 在暂存前拒绝。

### 2026-12-20 · stage: work · T-04 · V-04，AC-02

d89a76473。显式 --include-ignored authenticated_scalar_and_trap 制备 9.210s，命令 0.605s，执行 0.47s。build_aarch64_scalar_probe 从 console_compile 的受检纯标量 MIR 经 TrapProbe 与原语言 wrapper 发射，禁止零 nonce 和用户 stderr。inc(0) 与 inc(256) 进程均 1，前者空、后者真实 stderr 报 00000101；inc(-2) 报 ffffffff、OS 255。正常 inc(69) 无报告、OS 70，inc(2147483647) 算术溢出真实触发 mn.trap.add-overflow、OS 70。直接调用 scripts/ace_linux_suite.py 原 _language_wide_exit 和 _language_transport 解析捕获，错误 nonce、缺失、重复、伪造普通 eprint 不能给出宽值，低位不匹配具名错误。

### 2026-12-20 · T-05 · V-05、06，AC-03 · d71b8330782164e45199dd0f4549616ee8899a76

- 故障集首次制备 10.638s，运行命令 0.617s，4 项 2 绿 2 红。相对路径、/bin/false、伪产物、错件先过。LLD 真实报 undefined hidden symbol: ac_start，原断言漏 hidden。1.25 在 source.unsupported 前端停止，换为受检 s.char_at(1) 触发 ACE_LINUX_TEXT_OBJECT。复测 2.678s + 0.482s，2/2。缺符号、重复 _start、收据落点故障后原 ELF 和收据字节不变，无临时物，Hello 仍通过。旧入口、错机、错类型、坏段、PT_INTERP、PT_DYNAMIC、未定义符号、换入另一合法 ARM 程序验证层分开。平台 shim 与文本分别报 S3d。deadline_reaps_only_owned_processes 2.820s + 1.883s，1/1。实际 entered 后 1500ms 截止，cleanup completed=true，父子无运行态，独立 sleep 存活后单独回收，Hello 恢复。
- 统一门 00:11:53 开始，避让 OS-103 约 45s。cargo t --list 与四组 --select-only 0.272/0.060s，只读。GNU as 0.004/0.002s。cargo test --locked -p ace-native --lib --test spark_object_1390 --test spark_elf_1391 --no-run --message-format=json 为 7.584s，-- --list 为 0.153s，56+5+10。库和 1390 用 --test-threads=3 --skip closures_incremental::tests::audit1027_utf_02（Windows SDK 归 W2），命令 1.298s，53/53、5/5，执行 0.30/0.85s。2 项原 ignore 中 plan1385_v04_real_linked_elf_audit_and_publish_explicit 用 --ignored 1/1（命令 0.260s，执行 0.12s），原 PLAN1385_LEGACY_STORE 专项未执行。无全量 Windows 或来宾运行。
- 1391 以 §6 显式集成方式运行 10/10，命令 3.009s，执行 2.86s，含 7 个实链显式用例，零过滤。对本次 --no-run 产出的测试二进制逐个 --include-ignored --exact <name> --nocapture，以单进程外墙钟包含启动及清理，总 3.334s。未另分计清理。下表均为 test profile 的 spark_elf_1391 用例，≤10s。readelf、objdump、sha256sum 4 条命令共 0.006s。

| case | 判据 | 秒 |
|---|---|---:|
| authenticated_scalar_and_trap | 1/257、负数、70、原解析器 | 0.466278 |
| deadline_reaps_only_owned_processes | 父子、邻居、恢复 | 1.735146 |
| hello_and_1040_streams | LF、双流、跨单元 | 0.255435 |
| link_and_publish_recovery | 真链接拒绝和双件恢复 | 0.315638 |
| linker_selection | 隔离子进程三种 linker | 0.087713 |
| reject_changed_images_and_preserve_x86 | 坏头、段、导入、身份、x86 对照 | 0.237792 |
| runtime_and_platform_stay_closed | 受检文本和平台拒绝 | 0.099449 |
| stack_pages_syscalls_and_return | 栈、页、四和六参、原始 errno | 0.108258 |
| support_symbols_and_relocations | 两处重定位、六桩和符号 | 0.002845 |
| wrong_machine_before_staging | 混入 62 拒绝 | 0.002790 |

### 里程碑双端交接 · M3.5 · auto-lang / PLAN-1391 r3 · AC-01～03

revision=d71b8330782164e45199dd0f4549616ee8899a76，adopted 见 merge 记录。输入为本计划 §6、§9 所列锁、工具、源码和测试，分组配置 2f9da79214a3，驱动 b8f680ed4ce6。本机只签 Spark ARM64 CLI，结果、首次红和恢复见上。无独立发行包。以下两项集中待验，blocks=无普通合入阻塞。若发现影响交付的回归，停止采用，恢复 6fa63e219 的原入口、同版锁和独立良品目录再重放。

- **1391-W2-native / Windows-native / W2 · 1400**。Win64 PE/COFF、调用约定、启动早退、输出与异常清理。按 1400 §6 对 cargo t ace-native 和 case-ac-language-parity 分别 --prepare-only / --run-prepared，核 audit1027_utf_02 及相同 Hello、STREAMS、inc 源。预期 WindowsFastcall、COFF 8664、PE 正常入口，单 LF/0、双流逐字节/42、完整 1 与 257 可区分，正常 70 和 trap 分开。错架构拒绝、旧件可重用。排除 Linux/WSL。
- **1391-A-1040 / Aunix-x64-CLI / OS-102 V-09**。重建 1377 同版 x64 静态包，按指南 §6、§10 核来源版本与包/套件摘要，目标原生运行 ace-linux 的 linux_elf_1040，含 elf01、03、04、06。EM 62、_start、无动态依赖，Hello LF/0，双流 STREAMS/42，twin LF/7，缺 memcpy 真链接失败、换 ARM/错 ABI 拒绝，超时不伤邻居，恢复重跑。Spark 仅核同源 x86 链接结构与发布恢复，不复用不等价旧收据。
- **S3d、S3e、S4c、D4**。显式 LINUX_AARCH64，按 §6 制备；console_compile → console_authorize → console_native_build_elf_for_target → run_aarch64_elf。OS 状态与信号分列，纯 i32 标量观察走 build_aarch64_scalar_probe + 每次非零独立 nonce。_start、mn_pagesz、mn_syscall1..6、mn_exit 和 ac_start 接口见 §5.1。完整运行库、平台 shim、通用语言与桌面未开；1398 独立负责 AV FFI。

### 2026-12-20 · stage: review · review_scope: internal · needs_fix

在 d71b83307 复核 AC-03、V-06，发现只枚举若干文本 MIR 会漏掉同类调用。用 --message-format=json 绑定本轮 rlib，rustc --edition=2021 --extern ace_native=… 编译探针 2.365s，运行 0.307s。源为 fn main() int { let s = "ab"; print(EXPR); return 1 }。s.len()、s.clone() 和 s == "ab" 到达真实 LLD 后才分别报缺 ac_rt_text_scalars、ac_rt_own_from_lit/free、ac_rt_text_eq。s.len_bytes() 可链接，s.char_at(0) 已有 S3d 拒绝，s.to_owned() 前端不收。退回 work 补实际导入门、正反控及同类边界，T-05 待复核。

d71b83307 同版 cargo t ace-spark-platform-io ace-spark-av，按 --select-only、--prepare-only --out、--run-prepared --out 为 0.081/68.712/51.238s，两个 nextest 实际 12/12、4/4（2.048/48.159s），无错、无排除、未执行 0，分组发现与清理未分计。等待 prepare_1398 约 15s，核空闲启动后另一会话在制备期另开了 AV 目标发现。results.json SHA256 abbed162dc3f98cfc7f3d90cca4a722c54df4967b41cffebca395d0413b7aa86。

### 2026-12-20 · stage: work · outcome: pass · r3 · T-01～05 / AC-01～03

修复并冻结 d5fcda217c7ec1d5f00cb0aa7105e2ffbf53f66f，替代交接 revision d71b83307。按实际未定义导入在暂存前拒 ac_rt_、mn_coll_、mn_sched_，保留真实其它缺符号交给链接器。补前述三反例与中文 len_bytes 正控。定向 3/3，制备 10.366s，命令 0.456s，执行 0.32s。同一独立探针制备 2.246s，执行 0.153s，三件变为具名 S3d，len_bytes 成功，char_at 与前端拒绝保持。rustfmt 同步三个已改文件的存量格式，无新增依赖版本。

00:15:57 核 1398 交叉制备已退，再跑前述统一门，参数、排除及身份同上。两份观察器 0.005+0.002s，Native 制备 4.062s，发现 0.160s。库与 1390 命令 1.295s（53/53 用 0.31s、5/5 用 0.85s），原忽略实链另 1/1 命令 0.258s（执行 0.12s），1391 专测 10/10 命令 3.017s（执行 2.89s），单独计时含清理 3.438s。按上表顺序分别 0.477879、1.739051、0.321192、0.320743、0.087829、0.236749、0.101367、0.113129、0.002875、0.002840s。工具读表与摘要 0.009s。ARM Hello、x86 对照、支持对象、页槽及宽值捕获摘要与修复前相同。AV、平台 I/O 未涉及改动，本轮复用两组结果，合入门再核实际输入。

### 2026-12-20 · stage: review · review_scope: final · outcome: pass

T-06，AC-01～04。Codex 在同一会话冻结 d5fcda217c7ec1d5f00cb0aa7105e2ffbf53f66f 后按 r3 复核，另用 struct 独立解码、GNU 风格 ld.lld 缺符号实链、冻结二进制重放宽值与回收。内部发现已关闭。见[正式复审](../../reviews/plan-1391.md)（单独文档提交 814bbf853）。SD-01、02 修改现有组件。T-07 接冻结输入、采用和清理。

### 2026-12-20 · stage: merge · landed / canonical_verified / archived

两轮变基前后均通过 Linux 守卫，range-diff 7/7、8/8 等价。基面至 41a6b26ee 仅两案计划簿记。86748c4ad、03d3b298f、d89a76473、d71b83307、d5fcda217 依次对应 9cf880413、16688776e、76b6be5a3、c94053134、86b2a13ff。冻结实现最终采用 **86b2a13ffd34f17c95ea0a62b0c662f59b3c1b03**，git merge --ff-only 落地 **e61ba29f233618ecf42b9f46380955abb942ec57**。所有非文档文件与复审提交逐字节相同。复审文件、SD-01、SD-02 核 SHA256 前缀 b30cc43127f9、f955dd17750b、b64967f3c776。SD-02 顺修 947 归档引用。两端交接均采用此映射，OS-102 原指向在途路径的外仓引用交 auto-os 维护，接收方按本归档文件名查找。

- AC-05 复用冻结 Native 结果。最终在 be7c2d842（随后只改 947 引用和计划记录）重跑 cargo t ace-spark-platform-io ace-spark-av，--select-only 0.076s，--prepare-only 11.175s，--run-prepared 51.061s。开工核空闲，无等待。两次 nextest 12/12、4/4，调用 2.046/47.973s，子项校验真、排除与未执行均 0，发现/清理未分计。results.json SHA256 d44b18eef53e51387a9e43712c5703b5189b93634ad6eda76ae41ff272dd39e6。涉及 Native ELF 与平台号表、同源控制台，未改前端、AV 实现、A2R 或标准库。完整 Windows 混合组交 W2，旧 Linux x64 执行交 OS-102，不加 ACE 压力。
- GNU 兼容 LLD 23.1.5 参数 --entry=_start -static -o <tmp> <wrapper> <unit> <support> <shim>。四件 blake3 前缀 fce5fc0c2d63、14c63a522c42、ca5fd211ec77、aa371c2f0ff2。ARM Hello SHA256 998779037feedfc7624751a5eb1cb63a6df1a33f03af8504693024d624beca41，支持对象 f95842110aa46b46adfe3567cf461cae242dfde86fe53e3769ad6c7b5e8ebfa0，x86 对照 7f64a49068e4a1ecf19f0cb6831a4fec9595fd39ade91f5555c04ec53f285e71。归档只存摘要与重建方法，原始材料清理后核登记。
- 批量指针 f9486f370d8944e70cfc6c3b94907d8dddef64d9。1370 已有收据，1380、1390 触发仍归 Windows 主检出统一调度。1391 非十号，M3.5 未整体签收，未改指针。

### 2026-12-20 · stage: merge · cleaned · T-07 / AC-05 · pass

归档 8e7ada293e82f1cf33ee5354a2bea6144e17e00b。11 份文档 361 个本地相对引用、目录与锚点核对通过（0.0562s）。按 1390 同机 Linux 守卫核验主线祖先、Git 注册、分支、依赖、两树 clean、实际父链、挂载点、scripts/check-junctions.sh 与全深度链接扫描。可见同用户进程无占用，受保护项为 systemd、sshd、ssh-agent、sd-pam、sd_espeak-ng-mb。此轮未在 Windows、来宾或其他磁盘创建本案树、发行或安装副本。

| 已移除路径 | 文件数 | 逻辑字节 | 秒 |
|---|---:|---:|---:|
| ~/.codex/worktrees/lang-1391/auto-lang | 38024 | 13430371029 | 2.391 |
| 同组 auto-down | 1376 | 27489545 | 0.028 |
| ~/autostack/plan-artifacts/plan-1391 | 478 | 862775997 | 0.200 |

专树内 target 23060 件，驱动 target 69 件，脚本缓存 10 件。旧库测试固定在专树 docs/plans/attachments/889 产生 4 个 packed 与 publish-rollback 目录，共 38 件 / 1163822 字节，未入库，随树清理。其余探针、二进制、制备包、命令与输出均在本案材料区。Git 原生移除两树、已合入分支与空组，登记转 deleted，无持有。批量覆盖与到期窗口复核同上，Windows 集中批次未在 Spark 运行。

## 10. 待澄清事项

若当前语言宽退出依赖未移植运行时，先收敛到已受检的最小标量路径并保持原认证规则。若仍不可达，交原生后端责任人安排最小依赖，保持 AC-02 待验。缺 linker 交环境负责人核可用版本。
