---
plan_id: PLAN-1382
status: archived
feature_name: M3.5 S1b · AV 的 AArch64 系统调用与平台 I/O
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-18
plan_revision: 1
supersedes_spec_components: [docs/specs/stdlib/design/native-platform-io.md, docs/specs/auto-ac/linux-native-platform.md]
new_spec_components: []
touched_goals: [v06-m35-s1b, arm64-av-platform-io]
affects: [auto-av, auto-ac, stdlib, auto-test-case]
current_step: 7
total_steps: 7
---

# [PLAN-1382] M3.5 S1b · AV 的 AArch64 系统调用与平台 I/O

## 0. 变更摘要

把 AV 原生 Linux 平台层从 x86-64 专用实现扩展到 AArch64。先解开宿主执行和 AC 输出目标共用常量的耦合，保留原始字节、内存、失败与清理语义。

## 1. 目标

Spark 能真正运行 AV 所需的 Linux 系统操作。错误参数、权限被拒、子进程退出和资源收尾可观察。原 x86-64 目标生成不受编译机架构改变。

## 2. 架构方案

从 `crates/av-core/src/platform_io.rs` 的 LinuxPlatformIo 和 PlatformIoBackend 追到 linux_asm、linux_sysno、linux_oflags 和结构体读取。AV 依宿主选择实现，AC 的静态常量依输出目标选择。先拆分消费者再增加 ARM64 实现。

## 3. 技术栈

Rust、Linux UAPI、AArch64 与 AMD64、目标 C 头文件对照、Cargo、AV 平台语义。 [执行指南](../../guides/m35-spark-execution.md)给出证据目录和命令包装。所有拟增入口在完成对应任务前保持未执行。

## 4. 需求分析与背景调查

依据 [v0.6 总路线](../../roadmap-v0.6.md#v06-m35)、[Design 83](../../design/83-spark-native-linux-and-arm64.md#host)、[S1b 排期](../../design/strategy/v06-m35-delivery-roadmap.md#s1b)、[规范总览](../../specs/overview.md)和[平台 I/O 合同](../../specs/stdlib/design/native-platform-io.md)、[x86 Linux 现状](../../specs/auto-ac/linux-native-platform.md)。规划基面 auto-lang `b18d7d97e5`，采用时重新核对。

约 7206 行的 linux_asm 仅按 Linux 限定，内联汇编却使用 rax、rdi 等寄存器。号表包含 POLL、FORK、DUP2 等调用，fstat_fields 读取缓冲偏移。`crates/native/src/console.rs`、`crates/native/src/platform_io_linux.rs` 直接消费 AV 里的 linux_sysno。在 Spark 上全局换表会污染交叉输出。

**接手条件**　可先做源码清点。上机接 1379，组接入按 1381。先交 1385 一份 x86 读者列表与固定含义，改动公共名称前商定兼容导出。1370、1372 处理调度和错误，不改其 AV 帧路径。 按[共享文件分工](../../design/strategy/v06-m35-delivery-roadmap.md#writers)交接。用户已批准规划，实施分派后仅改 auto-lang 本案范围。外仓依赖按实际采用提交只读核对，需改动时交责任仓。

## 5. 详细设计

### 5.1 先隔离 x86-64 数据

1. 枚举 `linux_sysno::`、`linux_oflags::`、`linux_asm::`、`LINUX_SI_`、`linux_auxv_page_size` 以及平台内硬编码偏移。按调用者分宿主执行、目标常量和测试三类。旧 x86 表提供明确的 x86 身份给 AC 消费。若改引用，先核两处直接 AC 生成的实际常量。不要以当前 Rust 宿主决定 AC 的目标值。
2. 将原 x86 原始调用放在明确 OS 与 arch 条件内。AArch64 按目标 UAPI、实际编译器约定和现有资源限制提供调用。对缺少同名调用的操作逐项验证替代方式的等待语义、标志和错误。禁止复用同号不同义常量、空实现返回成功或整体禁用平台模块。无实现架构须有明确诊断。
3. 在材料目录用系统 C 头文件作独立参考，核 read/write/openat、文件状态、时钟、目录、进程、管道、poll 及内存映射所需布局。区分 libc 包装和内核实际结构。逐项检查 `map_open_flags`、`fstat_fields`、`attrs_by_open`、`linux_is_errno`。保留相关原 ABI 与不支持项，不引入新的默认动态依赖。

### 5.2 拟增原生控制

在 `crates/av-core/tests` 增加本案独立测试或接现有 conformance，注意 Cargo.toml 的 `autotests = false`。优先使用原公共入口。分层断言实际系统资源与受检程序。测试方法以 `plan1382_` 开头，注册后核真实发现。

- 用专属临时文件写入十六进制 41 00 E4 B8 AD 0A，seek 后读回 6 字节，对照系统文件元数据。再测空文件、缺失文件、同名目录、权限未授予和失败后重开。使用 `file_size`、`file_mtime_ms` 和独立系统 API 核实大小及时间，不假定文件时间严格递增。
- 实测页面大小 P，分别覆盖末字节、P、P+1 的受检界限、正常释放与无效句柄。非法访问只走已检查入口。用资源持有与最终映射状态确认释放。复查 errno 判定，失败不能变成大地址成功。
- 以本案简短子程序产生固定 stdout 与非零退出，再做可控超时和独立邻居存活。确认等待、管道端点关闭与子进程回收。用本机回环临时端口做一次双向数据与清理，外部服务不参与。仅触及本案创建的进程与文件。

**runner 的独立验收。** 取 `crates/native/tests/cases/linux_hello.at` 原字节，仿照 `crates/native/examples/ace-linux-hello.rs` 的 AV 部分，在测试夹具调用 `ace_av::console_host::compile`，保存 wire 为 hello.abc 和原 owner 为 av-owner.txt，记录源与文件摘要。原 example 后半还要链接 AC，不能把该步骤作为 AV 的依赖。若夹具放在 ace-av 一侧，避免给 av-core 增加反向依赖。将文件放在本轮 `$P` 后再运行下段。核 summary 的 outcome 为 success、entry_value 为 0，stderr 空。再用不存在的入口名执行到独立目录，应得到 entry mismatch。恢复原入口重放。

```bash
runner=target/debug/mn-linux-av-runner
test -s "$P/hello.abc" && test -s "$P/av-owner.txt"
owner=$(cat "$P/av-owner.txt")
run_m35 hello "$runner" "$P/hello.abc" "$owner" d_main console.stdout "$P/summary.json"
printf 'Hello, world!\n' | cmp - "$P/hello.out"
test ! -s "$P/hello.err"
```

### 5.3 回归范围

在 Spark 上验证原生 AV 实际行为；选一个 x86 目标控制确认输出目标常量与之前相同。Windows 执行原生 Win64 控制，x86 Linux 由 1377 的专用环境或同版可重用证据核实。不能把 Windows 端静态数值比对当作 Linux 程序已运行。

**下游交接**　向 1383 交最小 AV 程序和真实系统调用证据，向 1384 交文件、回环及资源限制，向 S3 交按架构分开的 UAPI 字段与未覆盖清单。 合入后同步[联合排期](../../design/strategy/v06-m35-delivery-roadmap.md#s1b)的状态、提交和归档入口。

### 规范增量

下列是拟沉淀内容。review 核实交付范围后才填写前置元数据。仅补实测而未改变合同的部分记原因，不用规划结果替代当前事实。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/stdlib/design/native-platform-io.md` | 增加 ARM64 已验操作、结构与资源终态 | 保持统一受检语义 | AC-01、AC-02 |
| SD-02 | modify | `docs/specs/auto-ac/linux-native-platform.md` | 标明 AV 宿主与原生目标常量选择边界 | 防止跨架构错码 | AC-03 |

## 6. 测试设计

**全部待执行。** work 逐项给出正反控和原始结果，review 独立核对，merge 验冻结输入与实际影响并集。所有计量都注明平台、准备、发现、运行和清理范围。

| ID | 输入与路径 | 预期及能识别的错误 | 验收 |
|---|---|---|---|
| V-01 | Spark 编译 ace-av-core 与最小进程输出 | 不再出现错误寄存器，真实写入与非零退出一致 | AC-01 |
| V-02 | 文件原始字节、元数据、空缺与失败恢复 | 读回 6 字节、缺失区别于空文件，失败无未授权副作用 | AC-02 |
| V-03 | 按实际 P 查内存与错误 | 合法访问可复验，越界受控拒绝，释放后无仍属本案的活动映射 | AC-02 |
| V-04 | 子进程、回环与超时控制 | 独立对端收到真实内容，超时有回收记录，邻居仍存活 | AC-02 |
| V-05 | 同一宿主分别请求 x86 目标和原生执行 | AC x86 保留其目标号表，错误混用可识别。重复核原 x86 真实结果 | AC-03 |

### 操作顺序

在获准的 Spark 原生 Bash 会话、本案专树根目录，先按[指南 §1](../../guides/m35-spark-execution.md)设置已登记的 `M35_SCOPE`、`PLAN_NO=1382` 与新一轮 `RUN_ID`，执行初始化段定义 `P` 和 `run_m35`。

```bash
run_m35 users rg -n 'linux_sysno|linux_oflags|linux_asm|LINUX_SI_|linux_auxv_page_size' crates/av-core/src crates/native/src
run_m35 pages getconf PAGESIZE
run_m35 avlib cargo check --locked -p ace-av-core --lib
run_m35 runner cargo build --locked -p ace-av-core --bin mn-linux-av-runner
run_m35 format readelf -hW target/debug/mn-linux-av-runner
```

初次编译失败保留日志，修复后重新执行。若使用独立 target，按 Cargo 产物路径读 ELF。新增控制接 conformance 时先 `cargo test --locked -p ace-av-core --test conformance -- --list` 发现，再定向 `cargo test --locked -p ace-av-core --test conformance plan1382_ -- --nocapture`，独立目标用其实际注册名。补 `crates/av/tests/cases/platform_io_1039.rs` 的 `pio01_av_std_streams_write_some_utf8_nul_and_partial_writes`、`vmem_av_os_region_bounds_borrow_and_failure_semantics` 及 1381 接入后的完整职责组。原平台按改动核 `ace-av` 与直接消费的 `ace-native`。

按[指南 §2](../../guides/m35-spark-execution.md#groups)核本次适用固定组。原生入口未就绪时保留诊断，不用选组或编译成功代替实跑。 Windows 只验自身与获准交叉制备，不在 Windows 或 WSL 执行 Linux 用例。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01 原生 ARM64 库和 runner 可构建并真实运行。 |
| AC-02 | work | V-02～04 覆盖文件、内存和进程等价语义，错误与回收已核。 |
| AC-03 | work | V-05 x86 消费不再依赖当前宿主选择，旧目标未退化。 |
| AC-04 | review | 独立核 UAPI、偏移和一处未同名操作，复查误将常量按宿主切换的反控。 |
| AC-05 | merge | 冻结平台用例和原消费者通过，状态与未支持项逐层交接。 |

## 8. 执行步骤

一案一树，预定 `plan-1382-dev`。分组参考 `D:/autostack/.wt/lang-1382/auto-lang` 或宿主已关联的本案专树，Spark 采用经核实的对应原生检出。已有实施树不重复创建。主检出维护本文件。登记 `D:/autostack/plan-artifacts/plan-1382/` 与远端实际路径，区分仓名，沿用下列任务 ID。

- [x] T-01 · work · 列 AV/AC 读者，重放首个构建错误，与 1385 锁定兼容边界（V-01、05，AC-01、03）。
- [x] T-02 · work · 接 T-01，按目标隔离旧表并实现 ARM 调用入口，先通 runner 与最小输出（V-01、05，AC-01、03）。
- [x] T-03 · work · 接 T-02，补文件与内存的真实控制和故障恢复（V-02、03，AC-02）。
- [x] T-04 · work · 接 T-02，逐项核时钟、管道、子进程、回环及清理，交 1384（V-04，AC-02）。
- [x] T-05 · work · 接 T-03、04，完成跨目标控制、职责组和 AV 交接（V-01～05，AC-01～03）。
- [x] T-06 · review · 接 T-01～05。独立复核 AC-01～04、从输入到真实消费者的证据、反控、平台排除、警告与遗漏。失败退回对应工作项，记录复审提交和 SD 结论。
- [x] T-07 · merge · 接 T-06。按 AC-05 验冻结并集、核合入身份及下游接收，沉淀规范、修归档链接、对账材料和受保护工作树，按本仓守卫与批量台账办理。

## 9. 复审记录

2026-12-17 · stage: new · PLAN-1382 r1 · outcome: pass · next: work（T-01 先核两侧常量消费者）。仅完成规划核查，未连接 Spark，未执行产品测试。按[指南 §4](../../guides/m35-spark-execution.md)记录后续任务和未验项。

2026-12-18 · stage: review & merge · PLAN-1382 · outcome: merged & archived（交付提交 `dff4ae5f9`，合入提交 `419e35588`，报告 [plan-1382](../../reports/plan-1382.md)）。
- **T-01..T-05 实证汇总（`1382-r01`～`r04`）**：
  - `V-01`（UAPI 对照与 runner 架构）：Spark `uapi_probe.c` 对系统头文件校验 `PAGESIZE=4096`、`linux_sysno_aarch64` 44 项、`linux_oflags_aarch64` 10 项（`O_DIRECTORY=040000`）、`linux_stat_layout`（128/16/48/88/96）、`POLL*`/`FIONREAD`/`PROT_RW`/`MAP_PRIVATE_ANON` 全吻合；`mn-linux-av-runner` 确认为 `ELF64` `DYN` `AArch64`（`readelf -hW`），`linux_hello.at` 实跑输出精确 `Hello, world!\n`（`outcome="success"`, `entry_value=0`），`d_missing_1382` 退出非零并报 `runner-infra`，重放恢复。
  - `V-02`～`V-04`（文件/内存/进程/回环）：[linux_platform_io_native.rs](../../../crates/av-core/tests/linux_platform_io_native.rs) 基准 5 项 + 新增 4 项 `plan1382_` 全 PASS；[spark_platform_io_1382.rs](../../../crates/av/tests/spark_platform_io_1382.rs) 3 项（含真实 fd 1/2 UTF-8+NUL `"你好\na\0b"`/`"err!"`、`LinuxPlatformIo` `mem_alloc(5000)`/越界/借用/`P=4096` 边界与缺失权限 pre-OS `host.unauthorized` 拒收、`Win32PlatformIo` 失败对照）全 PASS。`1382-r04` 中 `ace-spark-platform-io` **12/12 PASS**、`ace-spark-av` **4/4 PASS**、`ace-spark-stdlib` **13/13 PASS**、`infra-fixed` **132/132 PASS**。
  - `V-05`（x86 常量隔离）：记录 `crates/native/src/{platform_io_linux.rs,console.rs}` 共 10 处 `linux_sysno` 消费者；`plan1382_v01` 与 `plan1382_v05` 证实在 ARM64 宿主上 `linux_sysno`（`WRITE=1`/`MMAP=9`/`OPENAT=257` 等）及 `linux_oflags::O_DIRECTORY=0o200000` 保持 x86-64 原值且 `ace_native::console::console_compile` 正常。
- **Master 合入复验（`1382-merge` @ `419e35588`）与清理**：
  - `cargo t infra-fixed`：**132/132 PASS**（driver 4.038s）；`ace-spark-platform-io --prepare-only`（14.565s）+ `--run-prepared`（2.134s）：**12/12 PASS**（`mn-linux-av-runner` SHA-256 `e98a8660d0739ac061bb54299c05e00c1fc691627e472ba0cccf064233a4f6f1`）。
  - `SD-01` 沉淀至 [native-platform-io.md](../../specs/stdlib/design/native-platform-io.md) §5、`SD-02` 沉淀至 [linux-native-platform.md](../../specs/auto-ac/linux-native-platform.md) §4、路线图同步 `#s1b`；`plan-artifacts/plan-1382` 已删除，`.wt/lang-1382/{auto-lang,auto-down}` 经 `scripts/check-junctions.sh` 检查 clean 后连同 `plan-1382-dev` 一并移除。

## 10. 待澄清事项

宿主原始调用与现有行为可直接适配。需改变既有 no-libc 约束、系统权限或平台失败语义时，先交运行时负责人确认。不要在本案改直接 AC 的 AArch64 启动代码。
