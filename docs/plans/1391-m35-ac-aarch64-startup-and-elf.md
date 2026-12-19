---
plan_id: PLAN-1391
status: executing
feature_name: M3.5 S3c · AC Native AArch64 启动、ELF 链接与控制台实跑
author: [Codex]
created_at: 2026-12-18
updated_at: 2026-12-19
plan_revision: 3
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac, auto-test-case]
current_step: 1
total_steps: 7
---

# [PLAN-1391] M3.5 S3c · AC Native AArch64 启动、ELF 链接与控制台实跑

## 0. 变更摘要

**r3 · Spark 本地验收。** 接 1390 对象，在 Spark 实跑启动、退出、恢复和拒绝路径。 x86 生成、结构和错件测试在本机保留，旧 ELF 实际运行交 [OS-102](../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md) V-09。无需逐案启动来宾。按[交接模板](../guides/m35-spark-execution.md#w-handoff)在 §9 登记至 [W2 · 1400](1400-m35-windows-native-abi-acceptance.md)。本案复审核 Linux 实测、反控和登记完整性。普通 Windows 待验不阻塞本案合入归档，不得标成 Windows 通过。确认影响交付的回归先修复。

**主开发机为 DGX Spark（Linux AArch64）。** 将 1390 的受检 AArch64 函数对象链接为可原生执行的静态 ELF，完成最小启动、控制台、页大小、退出和失败恢复。与 UI 两案并行。直接 AC 的第一份可执行成果以真实 Spark 进程为准。

## 1. 目标

同源 Hello、双流、非零、宽退出及陷阱均经实际 AC 代码生成、目标链接、静态准入和本机运行。确认程序实际入口、内核栈与资源终态。交 S3d 可复用的支持对象接口。完整文本、集合、调度和产品 UI 不在此案扩面。

## 2. 架构方案

在受检 console 路径复用 1385 的目标描述和 1390 的对象接口，新增按架构选择的启动与系统调用支持。保持原 x86-64 支持对象字节语义。链接器与目标架构独立选择，执行前再次验证实际文件，失败后旧良品可用。

## 3. 技术栈

Rust、Cranelift、ELF64、AArch64、GNU 风格 LLD、readelf、反汇编与进程级观测。 在 Spark 原生检出实施和调试。Windows 只做适用的 Win64 控制、跨机协调与主检出簿记。OS-102 在集中窗口接 x86-64 回归。禁止在 Windows 或 WSL 运行 Linux 专项。

## 4. 需求分析与背景调查

依据 [v0.6 路线](../roadmap-v0.6.md#v06-m35)、[Design 83](../design/83-spark-native-linux-and-arm64.md#ac-native)、[S3c 排期](../design/strategy/v06-m35-delivery-roadmap.md#s3c)、[规范总览](../specs/overview.md)和[1390](archive/1390-m35-ac-aarch64-object-emission.md)、[Linux 平台](../specs/auto-ac/linux-native-platform.md)、[控制台](../specs/auto-ac/source-console-output.md)、[AAPCS64](https://github.com/ARM-software/abi-aa/blob/main/aapcs64/aapcs64.rst)和[Arm ELF](https://github.com/ARM-software/abi-aa/blob/main/aaelf64/aaelf64.rst)。规划依据包括 Windows 的 auto-lang `72fde995d3`、auto-ui `e9ac403a`，另核 Spark 已推的语言仓 `2f8369116f` 和 UI 仓 `8578ada3`。两端尚未在本轮合并。启动前按[第二批交接](../guides/m35-spark-execution.md#batch2)核实际采用提交、特性、锁及前置材料，按内容处理差异。

[linux_support.rs](../../crates/native/src/linux_support.rs) 的 `assemble_start`、`assemble_syscall_n`、`assemble_exit`、`emit_linux_support_object` 生成 x86-64 机器码和 R_X86_64 重定位。[console.rs](../../crates/native/src/console.rs) 组装单元、支持对象、shim 和 wrapper，部分路径引用 x86 WRITE。`platform_io_linux.rs` 的 `audit_elf_dependencies` 使用机器号 62。`tests/linux.rs` 仅为 Linux x86-64 编译，ARM 上的零发现不能证明完成。

**接手与并行**　T-01 可提前查链接器、现有退出约定和测试样本。正式发射接 1385、1390 的采用版本。复用 Spark 1382 的目标号表核查结果与页大小对照。1390 完成前不并改 emit、缓存与 Cargo 注册；本案先在独立夹具验证布局。与 1377 保持旧 Linux 验收包兼容。 用户已批准制定计划，分派实施后只在 auto-lang 专树修改本案范围。跨仓只读核验，确需外仓改动时把复现、调用方、修复要求和复验条件交相应负责人。按[写入分工](../design/strategy/v06-m35-delivery-roadmap.md#writers)协调。

## 5. 详细设计

### 5.1 目标支持对象

- 核对 1390 的真实对象、未定义符号和 ABI。按架构拆分支持对象生成，旧 x86 路径保留独立正控。ARM 分支生成 ELF64 小端 AArch64 对象，显式登记 `_start`、`ac_start`、`mn_pagesz`、`mn_syscall1..6`、`mn_exit` 的导入导出与对齐。按实际指令核目标重定位和 addend。禁止直接沿用 x86 位移、补丁偏移或机器号。
- 在改动 SP 前保留内核入口栈位置，按目标字长遍历 argc、argv、环境和 auxv。只核计数与受控样本，不记录完整环境。读 AT_PAGESZ，写入 `mn_pagesz`。缺失或损坏在受控夹具明确拒绝，不能用常量掩盖。核公共调用边界的 SP 16 字节对齐、返回地址和被调用者保存寄存器。用已授权的辅助入口读取实际槽值，与 `getconf PAGESIZE` 比对。不要把 AV 自读 auxv 当作 AC 观察。
- 查目标系统头文件并对照 1382 号表。按调用约定把内部函数参数送入目标系统调用入口，保留原始返回和错误区间。先核 stdout/stderr 的 write 与退出，再用受控样本覆盖第四参数及六参数到达、错误返回和收尾。只测试本案临时资源。正常 main 返回由 wrapper 处理，意外返回和真实陷阱保留原 70 约定。

### 5.2 从同一目标描述到执行

1. 追 [console_native_build_elf](../../crates/native/src/console.rs) 的 `emit_console_shim_elf`、`emit_console_wrapper_elf`、单元发射、可选 platform shim 和 runtime。所有实际采用的对象须来自同一目标。首批允许无需额外运行库的最小受检输出。涉及只为 x86 准备的 `ACE_LINUX_TEXT_OBJECT` 或其他未移植运行库时，在链接前具名拒绝，交 S3d。不得静默删除业务指令或降为解释执行。
2. [link_driver.rs](../../crates/native/src/link_driver.rs) 的 `link_elf_with_libs_opts` 在 Linux 读取 `ACE_LINUX_ELF_LINKER` 的绝对路径。原环境覆盖分支按 GNU 风格调用，不能把未指定风格的通用 rust-lld 当作 ld.lld。记录实际参数、版本、所有输入摘要、入口和产物。拒绝相对路径、错误机器、未定义符号和不兼容支持库。沿用输出预算、截止、临时目录、备份及失败回滚，禁止放宽重复符号规则。
3. 在 [platform_io_linux.rs](../../crates/native/src/platform_io_linux.rs) 的现有审计旁补目标感知检查，保持旧 `elf64_x86_64_exec` 字段原义。核 ET_EXEC、EM_AARCH64、入口落在可执行段、加载段范围、实际页大小兼容、无解释器、无动态依赖、无未解析导入。只对通过检查的文件用 [linux_exec.rs](../../crates/native/src/linux_exec.rs) 的 `run_elf_console_lane` 或 `run_linux_argv` 运行。绑定被验文件与实际启动路径，错件零启动。
4. 先只为该最小可执行范围解除 1385 的未实现拒绝。保持其它语言入口和 AC 桌面边界。出错时区分前端、对象、链接、准入、执行、信号和清理，不能将编译器错误算作负向链接成功。

### 5.3 业务、宽退出与恢复

复用 [1040](../../crates/native/tests/cases/linux_elf_1040.rs) 的 `elf01_linux_elf_real_run_bytes_and_exit` 字节预期、`elf04_undefined_external_symbol_link_red_control` 与 `elf06_linux_deadline_targeted_cleanup` 的方法。保留原 x86 专组。拟新增 `crates/native/tests/spark_elf_1391.rs`，按 `autotests = false` 显式注册。设 `M35_ELF_OUT` 时导出本轮最小 Hello、支持对象、入口及构建摘要供独立检查。

核 [linux_lang.rs](../../crates/native/src/linux_lang.rs) 和 `emit_lang_exit_shim_elf` 的原宽退出协议，选择可到达的受检标量入口。以 1 与 257 等低位相同的返回值判别完整 i32 报告。若某入口只提供 OS 状态，明确区分，必须另经真实宽退出报告路径验证。对缺报告、错误 nonce、伪造普通输出和真实陷阱分别判定。不能通过读取已知输入替代运行结果。失败轮隔离并证明上一版 Hello 仍可重跑。

**下游交接**　给 S3d、S3e、S4c 交目标启动接口、运行方法、原始退出与清理结果、可用范围和仍具名拒绝的库。保留 1377 原 x86 判据。 采用后同步[本案排期](../design/strategy/v06-m35-delivery-roadmap.md#s3c)的实际版本、状态与归档入口。

### 规范增量

以下为拟沉淀内容，review 按实际交付核定前置元数据。没有合同变化时在 §9 写原因。保留原平台已有约束。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/linux-native-platform.md` | x86 支持对象和执行审计 → 独立 ARM 启动及静态 ELF 验证 | 保证两种 ISA 各自可核 | AC-01、AC-03 |
| SD-02 | modify | `docs/specs/auto-ac/source-console-output.md` | 增加 AArch64 最小控制台双流、退出与限制 | 分清 OS 状态与语言结果 | AC-02、AC-03 |

## 6. 测试设计

**本案全部待执行。** 现有前置结果只证明已签范围。work 核同源正反控，review 独立抽查，merge 在冻结提交验证受影响并集。按机器和路径分别列发现、执行、忽略、未执行、首败、重放与耗时，不用进程退出码代替业务结果。

| ID | 输入和路径 | 可独立判断的结果 | 验收 |
|---|---|---|---|
| V-01 | 1390 单元和本案支持对象、故意混入 x86 对象 | 符号与重定位闭合，错误输入链接前被识别 | AC-01 |
| V-02 | 入口栈、实际 auxv、页大小与缺页项夹具 | 真实槽值等于本机 P，栈与调用约定正确，错误不能被硬编码掩盖 | AC-01 |
| V-03 | 原 Hello 与 1040 双流、受控系统调用参数 | 真实进程 Hello 后一个 LF、空 stderr、退出 0。双流按原例含 NUL 逐字节一致，退出 42 | AC-02 |
| V-04 | 1、257、真实陷阱和无效报告 | 完整返回可区分，70 的来源可证，假报告不能判成功 | AC-02 |
| V-05 | 错误链接器、缺符号、错 ELF、动态依赖和超时 | 分层拒绝，旧产物可重开，超时仅回收目标与本案子进程 | AC-03 |
| V-06 | 同源 x86 ELF、Windows 样本登记、未接运行时样本 | 本机核旧 ELF 结构，交 OS-102 验旧 ABI、入口和结果，未支持范围具名拒绝。将早退、双流和恢复对照交 W2 | AC-03 |

### 操作顺序

在 auto-lang 本案专树根、原生 Spark Bash 中按[指南 §1](../guides/m35-spark-execution.md)设 `PLAN_NO=1391`、登记的 `M35_SCOPE` 与全新 `RUN_ID`，初始化 `P` 和 `run_m35`。先读 §4 核条件。下列标为拟增的入口仅在相应任务实现后使用。入口名字有变时同步实际命令。一次运行一份输出。

```bash
run_m35 rev git rev-parse HEAD
run_m35 pages getconf PAGESIZE
run_m35 paths rg -n 'emit_linux_support_object|emit_console_unit_elf|mn_pagesz|audit_elf_dependencies|ACE_LINUX_ELF_LINKER' crates/native/src
test -x "$ACE_LINUX_ELF_LINKER"
run_m35 linker "$ACE_LINUX_ELF_LINKER" --version
run_m35 objects cargo test --locked -p ace-native --test spark_object_1390 -- --nocapture
```

最后一条接 1390，若实际目标名已调整按交接核实。T-02～T-04 后执行。先由专测内部完成静态检查和实际业务断言，再对导出的同一字节独立复核。额外手工重放前须确认摘要与静态准入。

```bash
run_m35 list cargo test --locked -p ace-native --test spark_elf_1391 -- --list
run_m35 verify env M35_ELF_OUT="$P/proof" cargo test --locked -p ace-native --test spark_elf_1391 -- --test-threads=1 --nocapture
run_m35 support readelf -hW -sW -rW "$P/proof/support.o"
run_m35 image readelf -hW -lW -dW -sW "$P/proof/hello.elf"
run_m35 start objdump -dr "$P/proof/hello.elf"
run_m35 digest sha256sum "$P/proof/hello.elf"
```

恢复与反控均用独立副本，检查实际收尾及所有退出路径。保留原工具身份。W2 在 Windows 按影响集中核 `ace-native`、`case-ac-language-parity`，x86 ELF 的 1040 路径由 OS-102 验证，1377 旧证据须有等价依据。

按[指南 §2](../guides/m35-spark-execution.md#groups)核实际适用组。保持 ace-linux 的原 x86-64 边界。若需新增 Spark 固定组，先与当前驱动负责人对接并证明实际发现。 与 1380 性能计量及其他大编译错峰，不把完整压力套件加入每案。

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
- [ ] T-02 · work · 接 T-01、1390。实现启动和最小系统调用，注册独立目标，核 V-01、V-02 对象及入口部分。
- [ ] T-03 · work · 接 T-02。接目标 console 发射、链接和执行前审计，跑 V-01～V-03，核 AC-01 与 Hello、双流。
- [ ] T-04 · work · 接 T-03。验证宽退出、错误报告和陷阱，完成 V-04、AC-02。
- [ ] T-05 · work · 接 T-04。故障注入、旧产物恢复、超时回收与旧 ELF 结构核查，交 OS-102 重放，登记 W2 平台检查，完成 V-05、V-06、AC-03。
- [ ] T-06 · review · 接 T-01～T-05。独立核对 AC-01～AC-04、实际入口与消费者、负控、未验项、警告和 SD-01、SD-02，失败退回相应工作项，补 §9 记录。
- [ ] T-07 · merge · 接 T-06，按 AC-05 在冻结版本核验证并集、主线身份与交接，沉淀规范，更新链接、归档并核两端材料和工作树守卫。按本仓批量台账查覆盖和到期条件。

## 9. 复审记录

2026-12-18 · stage: new · PLAN-1391 r1 · outcome: pass · next: work（先核 GNU 链接器与 1390 交接字段）。用户批准 M3.5 第二批四案。规划依据见 §4 及 Design 83 r4。本轮只核文档、入口与依赖，没有执行产品测试或签收前置以外的结果。后续按 T/V/AC 记录采用提交、原始命令、退出、关键观测、未验和下一步。

2026-12-19 · stage: new · PLAN-1391 r2 · outcome: pass · next: work（按 §8 首个未完成项继续）。用户批准集中验收。保留 1390 真实对象、Spark 启动和 Aunix 旧 ELF 对照，Windows 启动、返回与原生恢复交 W2。 此修订取代旧记录中等待普通 Windows 回执的条件，原有实测、首败和回执请求保留，不代勾任何步骤。合入前在此记录来源提交、影响面、检查名、目标、独立预期、回退及接收计划 [W2 · 1400](1400-m35-windows-native-abi-acceptance.md)。

2026-12-19 · stage: new · PLAN-1391 r3 · outcome: pass · next: work / T-01，T-02 先核 1390。按用户批准的 M3.5 路线 r16 修订。Spark 核对象、启动或缓存的本机义务。旧 x64 运行转 OS-102，W2 保留 Win64。旧回执仅在输入等价时复用。 保留原状态、已验范围与历史记录。此处只评审计划，不计产品实测。

### 2026-12-19 · stage: work · r3 · T-01

已分派，主检出单写本案计划。专树 ~/.codex/worktrees/lang-1391/auto-lang，plan-1391-dev，基线 6fa63e219dfdfcbc88a9a9011cb82c95f01eddeb 含 1385 的 81f8488cfb 和 1390 的 993cb35f22。auto-down 同组 detached 48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9。Cargo.lock SHA256 f5eecabe5c8764389f3123f00075d90bfb179ea9ad05818eb841aaf3ba2024c1。登记 ~/autostack/plan-artifacts/plan-1391/auto-lang，1398 独立负责 AV FFI。

Ubuntu 24.04.3 NVIDIA_DGX_Spark，rustc 1.100.1 aarch64-unknown-linux-gnu，getconf PAGESIZE=4096。ACE_LINUX_ELF_LINKER 采用 $(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld，--version 返回 GNU 兼容 LLD 23.1.5，SHA256 d15019606d781d75db51731b8cd24e44146f4d61d03f3cb2e4a06ec95322bcbd。核 asm-generic/unistd.h 与 1382 号表，openat/close/write/exit_group/munmap/mmap=56/57/64/94/215/222。GNU as 和 objdump -dr 独立对照入口。_start 调 ac_start，mn_pagesz 八字节槽，mn_syscall1..6 传 x8 及 x0..5，mn_exit 终止。1040 elf01 两次 LF、内嵌 NUL 与 42，elf04 真缺符号，elf06 目标树消失且邻居存活。1258 正常 1 无报告，257 须匹配 nonce、00000101 和 OS 1，真陷阱另核 70。

## 10. 待澄清事项

若当前语言宽退出依赖未移植运行时，先收敛到已受检的最小标量路径并保持原认证规则。若仍不可达，交原生后端责任人安排最小依赖，保持 AC-02 待验。缺 linker 交环境负责人核可用版本。
