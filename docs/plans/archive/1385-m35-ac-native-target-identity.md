---
plan_id: PLAN-1385
status: archived
feature_name: M3.5 S3a · AC Native 目标、ABI 与缓存隔离
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-19
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-ac/linux-native-platform.md, docs/specs/auto-ac/language-native-lane.md]
new_spec_components: []
touched_goals: [v06-m35-s3a, ac-native-target-identity]
affects: [auto-ac, auto-test-case]
current_step: 7
total_steps: 7
---

# [PLAN-1385] M3.5 S3a · AC Native 目标、ABI 与缓存隔离

## 0. 变更摘要

为直接 AC 引入显式目标描述和缓存隔离。原 Win64、Linux x86-64 照常工作。新增 Linux AArch64 可识别、可区分且在发射未就绪时明确拒绝。

## 1. 目标

构建机、输出目标与实际运行环境互不替代。目标必须贯穿选择、ISA、对象、ABI、运行时、链接与缓存。旧产物不会被 ARM64 请求误用，未完成的目标不会回退成其他架构。

## 2. 架构方案

沿 `crates/native/src/mn_target.rs` 的 MnOsTarget、`config.rs` 的固定常量、`emit.rs::make_isa_for`、`linux_lang.rs` 的公开入口直到链接、缓存和装载。先加明确目标描述和能力检查，保留旧 API 的映射，后续 S3b/c 再交真实 ARM 对象与入口。

## 3. 技术栈

Rust、Cranelift 0.126、对象文件与缓存身份、Win64 PE、Linux ELF。可先在 Windows 做目标模型测试。 [执行指南](../../guides/m35-spark-execution.md)给出证据目录和命令包装。所有拟增入口在完成对应任务前保持未执行。

## 4. 需求分析与背景调查

依据 [v0.6 总路线](../../roadmap-v0.6.md#v06-m35)、[Design 83](../../design/83-spark-native-linux-and-arm64.md#native)、[S3a 排期](../../design/strategy/v06-m35-delivery-roadmap.md#s3a)、[规范总览](../../specs/overview.md)和[AC Linux 合同](../../specs/auto-ac/linux-native-platform.md)、[直接原生语言路径](../../specs/auto-ac/language-native-lane.md)。规划基面 auto-lang `b18d7d97e5`，采用时重新核对。

`MnOsTarget` 目前仅 WinMsvc 与 LinuxGnu，后者使用 `MN_TARGET_LINUX` 对应 x86_64-unknown-linux-gnu。`is_elf`、`call_conv`、`link_entry` 和 `runtime_tag` 各有不同语义。现有 `linux_support.rs` 是手工 x86-64 对象，不能作为 ARM64 入口。Cargo 显式特性与构建机默认 ISA 需对照实际依赖图。

**接手条件**　可先核旧目标。与 1382 约定常量边界，主写目标模型与选择入口。与 1371、1372、1374 冲突的 native 降层文件先等待写入权释放。无需等待 ARM64 代码生成完整。 按[共享文件分工](../../design/strategy/v06-m35-delivery-roadmap.md#writers)交接。用户已批准规划，实施分派后仅改 auto-lang 本案范围。外仓依赖按实际采用提交只读核对，需改动时交责任仓。

## 5. 详细设计

### 5.1 先固定旧合同

记录两个旧目标的 triple、私有 ABI 标记、运行时标记、调用约定、入口与退出函数，追到 `build_direct_ac_linux`、`build_direct_ac_linux_project`、`make_isa_for_level` 及缓存查找。查 `LinuxGnu`、`is_elf()` 和全部硬编码 X86_64，分为平台选择、架构选择与文件格式判断。不能用 ELF 等价于 x86 或用 Linux 等价于同一种外部调用规则。

拟增内部目标描述，职责是从受检参数解析 OS/CPU/ABI、对象格式和运行时策略。保留原类型入口的精确映射与已发布默认行为。Linux ARM64 首个目标为 `aarch64-unknown-linux-gnu`，外部 AAPCS64 与私有 ABI 分列。对未知组合、截断三元组、误用 host 默认值和不兼容运行库先拒绝。避免仅在枚举新增成员后让旧通配分支吞入 ARM。

### 5.2 分清识别目标与可以交付

拟在 `mn_target.rs` 旁增加 `plan1385_` 单测，测试只读能力与实现可用性的区别。保留原两个目标生成路径，在已识别但未实现的 ARM 输出入口返回既有结构化错误类别和明确原因。核无 x86 对象、无假成功、无覆盖旧包；不得仅更换 triple 后调用 `emit_linux_support_object`。新增 CLI 选项不是前置，先用真实内部受检入口验证。

从 `crates/native/Cargo.toml` 到 Cranelift 特性图，分别记录本机 ARM、交叉 x86 构建需要的后端。指定 ISA 不存在时应诊断而不是回退。S3a 只承担目标准入、身份和通路保护，不把可创建的 ISA 当成已能生成可执行文件。

### 5.3 可被错误实现击中的缓存控制

同一输入跑 x86 A → ARM B → x86 A。核 A 目标键稳定，B 与 A 不同，B 拒绝后原 A 仍可用。交换同源目标对象头、运行时标签和目标描述的隔离副本，必须在消费前被拦。分别验证冷键与恢复键，不能只比 enum 字符串。若目标尚不能写 B 对象，从真实缓存键函数和旧 A 的错误请求做反控。保持目标无关的前端事实可共享。更换强制兼容字段时明确旧版本失效与重建，禁止全局清缓存。

**下游交接**　给 S3b 交字段定义、原生与交叉目标矩阵、守卫位置和兼容控制。向 1382 与 S4 交目标常量及 ABI 选择方式，避免平行定义。 合入后同步[联合排期](../../design/strategy/v06-m35-delivery-roadmap.md#s3a)的状态、提交和归档入口。

### 规范增量

下列是拟沉淀内容。review 核实交付范围后才填写前置元数据。仅补实测而未改变合同的部分记原因，不用规划结果替代当前事实。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/linux-native-platform.md` | 补旧目标映射、ARM 可识别与暂不可发射的边界 | 防止隐式回退 | AC-01、AC-02 |
| SD-02 | modify | `docs/specs/auto-ac/language-native-lane.md` | 补目标、恢复和错件校验的可观测结果 | 核缓存隔离 | AC-03 |

## 6. 测试设计

**全部待执行。** work 逐项给出正反控和原始结果，review 独立核对，merge 验冻结输入与实际影响并集。所有计量都注明平台、准备、发现、运行和清理范围。

| ID | 输入与路径 | 预期及能识别的错误 | 验收 |
|---|---|---|---|
| V-01 | WinMsvc、LinuxGnu 原字段和真实旧入口 | 原 triple、ABI 和运行时策略保持，旧产物按原目标可消费 | AC-01 |
| V-02 | 显式 ARM64、无效 OS/ABI 和缺指令后端 | 有效描述可区分，未实现的发射或未知组合具名拒绝，零错误发布 | AC-02 |
| V-03 | 同一源码 A/B/A 和冷暖恢复 | 目标相关键不同，重复 A 可用，未复用 A 为 B 输出 | AC-03 |
| V-04 | 原件换标签、错误机器头或运行库副本 | 错误副本使用前失败，清单声明不能覆盖实际文件，原件仍可用 | AC-03 |
| V-05 | 1382 共享常量与 Cargo 实际 ISA 特性 | 目标选择不依赖执行机，实测和待 S3b 的能力分开 | AC-02 |

### 操作顺序

在获准的 Spark 原生 Bash 会话、本案专树根目录，先按[指南 §1](../../guides/m35-spark-execution.md)设置已登记的 `M35_SCOPE`、`PLAN_NO=1385` 与新一轮 `RUN_ID`，执行初始化段定义 `P` 和 `run_m35`。命令用于原生依赖图检查。先在 Windows 时使用下方单独的 Windows 控制。

```bash
run_m35 owners rg -n 'MnOsTarget|LinuxGnu|MN_TARGET_LINUX|is_elf\(|linux_sysno' crates/native/src
run_m35 features cargo tree --locked -p ace-native -e features -i cranelift-codegen
run_m35 metadata cargo metadata --locked --format-version 1 --no-deps
run_m35 build cargo check --locked -p ace-native --lib
```

拟增单测后先查 `cargo test --locked -p ace-native --lib -- --list`，再定向 `cargo test --locked -p ace-native --lib plan1385_ -- --nocapture`。核发现、执行与真实原因。若 ARM 宿主因 1382 尚未合入阻断，保留首错，先做 Windows 上的同一逻辑控制。以下命令只在本案 Windows 专树运行，`$P` 使用本案新的 Windows 登记轮次。

```powershell
cargo t ace-native --prepare-only
if ($LASTEXITCODE) { throw 'native preparation failed' }
cargo t ace-native --test-name elf03_windows_twin_real_pe --out "$P/win-pe"
if ($LASTEXITCODE) { throw 'check PE twin' }
```

Windows 冻结组验 `ace-native`、`case-ac-language-parity`。x86-64 Linux 的已有 ELF 交 1377 专机重放适用样本，核真实受影响层。记录身份与差异。

按[指南 §2](../../guides/m35-spark-execution.md#groups)核本次适用固定组。原生入口未就绪时保留诊断，不用选组或编译成功代替实跑。 Windows 只验自身与获准交叉制备，不在 Windows 或 WSL 执行 Linux 用例。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01 旧合同及现有入口可复验。 |
| AC-02 | work | V-02、05 支持级别显式，未就绪时无错误架构输出。 |
| AC-03 | work | V-03、04 正负控制实际经过缓存生产和恢复路径，旧包保持。 |
| AC-04 | review | 独立查 host/target 误用、通配分支、旧枚举兼容与负控敏感性。 |
| AC-05 | merge | 冻结原目标回归和新描述验证通过，S3b 能明确接手剩余实现。 |

## 8. 执行步骤

一案一树，预定 `plan-1385-dev`。分组参考 `D:/autostack/.wt/lang-1385/auto-lang` 或宿主已关联的本案专树，Spark 采用经核实的对应原生检出。已有实施树不重复创建。主检出维护本文件。登记 `D:/autostack/plan-artifacts/plan-1385/` 与远端实际路径，区分仓名，沿用下列任务 ID。

- [x] T-01 · work · 建双目标字段与调用图，确认 1382 共享常量职责（V-01、05，AC-01、02）。
- [x] T-02 · work · 接 T-01，加内部目标描述和兼容映射，补合法与非法控制（V-01、02，AC-01、02）。
- [x] T-03 · work · 接 T-02，核发射前拒绝和 ISA 特性选择，不调用错误支持对象（V-02、05，AC-02）。
- [x] T-04 · work · 接 T-02，补冷暖键、原件与错误副本的 A/B/A 验证（V-03、04，AC-03）。
- [x] T-05 · work · 接 T-03、04，核原平台及原生构建结果，交 S3b 与 S4（V-01～05，AC-01～03）。
- [x] T-06 · review · 接 T-01～05。独立复核 AC-01～04、从输入到真实消费者的证据、反控、平台排除、警告与遗漏。失败退回对应工作项，记录复审提交和 SD 结论。
- [x] T-07 · merge · 接 T-06。按 AC-05 验冻结并集、核合入身份及下游接收，沉淀规范、修归档链接、对账材料和受保护工作树，按本仓守卫与批量台账办理。

## 9. 复审记录

2026-12-17 · stage: new · PLAN-1385 r1 · outcome: pass · next: work（T-01 可从原两目标开始）。仅完成规划核查，未连接 Spark，未执行产品测试。按[指南 §4](../../guides/m35-spark-execution.md)记录后续任务和未验项。

### 2026-12-19 · stage: work（T-01）· Windows 主办

- **身份**　host `Windows 10.0.26300 x86_64`、`rustc 1.98.0 (88d9e12ae 2026-08-18)`、`cargo-nextest 0.9.138`；worktree `D:/autostack/.wt/lang-1385/auto-lang` @ `plan-1385-dev`；基面 `master e305668a703d58cc9a6018c8322a7674fb8249ff`（规划基面 `b18d7d97e5` 按指南 §1.1 映射，采用时以当前 master 为准；`mn_target.rs`/`config.rs`/`linux_support.rs` 与 §4 调查一致）。材料区 `D:/autostack/plan-artifacts/plan-1385/`（`.retention/policy.json` 已登记 in-flight）。所有者为本会话：会话列表无其他 1385 执行者，接手前无 `plan-1385-dev` 分支或 `lang-1385` 组。依赖 `auto-down` 兄弟树 detached@`48cd962`，本案不消费。
- **环境更正（等价）**　指南 §1 的 `[[ "$(pwd -P)" == "$(git rev-parse --show-toplevel)" ]]` 在本机 Git Bash 恒假（`/d/…` 对 `D:/…`）。`m35-init.sh` 以 `cygpath -m` 归一后比较，意图不变（当前目录必须正是本案专树根）。首轮 `1385-w01`：`owners`/`features`/`metadata` 均 `exit=0`。
- **占用**　开工时另有 `lang-1377`（musl 交叉构建）、`parser-012`（Plan 012 测试）在编译，`auto-ui-p274` 自 09:37 起有一个 `window2d` 测试进程。未启动或停止他人进程；开发期构建限 `-j 4`，空闲内存约 6.8 GB。

**T-01 · 两个已交付目标的字段（V-01）**

| 字段 | `WinMsvc` | `LinuxGnu` |
|---|---|---|
| triple | `x86_64-pc-windows-msvc`（`MN_TARGET`） | `x86_64-unknown-linux-gnu`（`MN_TARGET_LINUX`） |
| 私有 ABI | `msvc-x64/priv-i32-bool-v1`（`MN_ABI`） | `sysv-x64/priv-i32-bool-v1`（`MN_ABI_LINUX`） |
| 运行时标签 | `trace=hir.test.trace.v1,trapexit=70` | `trace=hir.test.trace.v1,trapexit=70,exit=exit_group-raw` |
| 私有调用约定 / 外部 C ABI | `WindowsFastcall` / win64 | `SystemV` / System V |
| 退出 / 入口 | 导入 `ExitProcess` / PE 入口 `ac_start` | `mn_exit`（`exit_group` 231）/ 支持对象 `_start` 再 `call ac_start` |
| 对象 / 机器 | COFF relocatable → PE，machine `0x8664` | ELF64 relocatable → 静态 ET_EXEC，`e_machine` 62 |
| ISA / 特性 | `lookup(triple)` / `x86` | `lookup(triple)` / `x86` |
| 缓存 | A09 `mn-coff 1`、A16 typed、A10 `mn-link 1`、A17 source memo | A09E `mn-elf 1`（schema `ac1040/a09-elf/v1`） |

**调用图分类（`rg` 命中 104 处）**

| 类别 | 位置 | 判断 |
|---|---|---|
| 平台选择（OS 边界） | `MnOsTarget::{exit_import,link_entry,runtime_tag}`；`sched.rs:345`（Win32 live-resources 审计导入）、`:362`（退出符号）、`:370`（宽退出 shim）；`console.rs` 各 `*_elf` shim/wrapper；`platform_io.rs`(Win32) 对 `platform_io_linux.rs`；`linux_support.rs` | Windows 与 Linux 的 OS 语义，ARM 不改变 |
| 架构选择（x86-64 硬编码） | `linux_support.rs` 手工 x86-64 机器码、`Architecture::X86_64`、`R_X86_64_PLT32/PC32`、`exit_group`=231；`coff_buffer.rs:121,146`；`emit.rs:20 WINCALL` 与各 `CallConv::WindowsFastcall/SystemV` 字面量（架构＋OS ABI）；`platform_io.rs`/`platform_io_sys973.rs` 的 Win64 结构偏移；`{collections,typed,sched}_runtime.rs` 身份哈希的 `CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_` 前缀 | 全部只有 x86-64 实现，ARM 无对应物 |
| 文件格式（按实际字节） | `cache.rs` `UnitFormat::{Coff,Elf}`、`mn-coff 1`/`mn-elf 1`、`put_unit_elf` 目标检查；`av::elf_admission::check_elf_relocatable`（硬判 `EM_X86_64`）；`platform_io_linux.rs:1211` 的 `e_machine == 62`，经 `elf64_x86_64_exec` 被 `linux_lang.rs:856` 消费 | 事实判断，保留 |
| 混淆与通配分支 | `MnOsTarget::is_elf()` 即 `matches!(self, LinuxGnu)`（全仓零调用，把 Linux≡ELF64≡x86-64 并为一谈）；`sched.rs:345,362,370`、`collections_lower.rs:4424` 均为「等于 `LinuxGnu`，否则落入 Windows 臂」 | **给 `MnOsTarget` 加第三成员会被当作 Windows**，故本案保持其封闭 |

旧入口汇合链：`build_direct_ac_linux{,_with_path,_with_sched,_with_foreign}` 与 `build_direct_ac_linux_project{,_with_sched}`、`build_stdlib_ac_linux` → `build_module_elf` → `build_{closures,collections,generic}_elf` → 各 `emit_*_elf*` → `emit_unit_coff_mode` → `make_isa_for(LinuxGnu)` → `make_isa_for_level` → `isa::lookup(triple)`；每臂另取 `linux_support::emit_linux_support_object()`，再 `link_elf_with_libs{,_opts}` → `publish_and_audit` → `audit_elf_dependencies`。`console::console_native_build_elf` 经 `emit_console_unit_elf` 汇入同一点。缓存查找：A09E `elf_unit_key`/`get_unit_elf` 在产品驱动中无调用方（仅 1040 `elf03`）；A09 与 A10（`get_link_manifest_for` 的 `man.target != MN_TARGET`）、A17（pipeline id 用 Windows 常量）均为 Windows 车道。

**Cranelift 特性图（V-05）**

`cargo tree --locked -p ace-native -e features -i cranelift-codegen`：`cranelift-codegen 0.126.2` 只经 default 启用 `host-arch`、`timing`、`unwind`、`std`，**没有显式 `x86` 或 `arm64`**。registry 源确认 `default = ["std","unwind","host-arch","timing"]`，build.rs 仅按 `TARGET` 的架构发出 `feature="<宿主 ISA>"`，`lookup` 对未启用后端返回 `SupportDisabled`。

| 构建宿主 | 本机 ARM 目标 | 交叉 x86 目标（两个旧目标） |
|---|---|---|
| Windows x86-64（本案） | 需 `arm64`，当前未启用 | 已有（`host-arch` → `x86`） |
| Spark AArch64 | 已有（`host-arch` → `arm64`） | 需显式 `x86`，当前未启用，两个旧目标的 ISA 查找均为 `SupportDisabled` |

本案不改 Cargo 特性：注册与构建成本归 S3b（1390）。S3a 只保证缺后端时按 triple、特性名和阶段具名诊断，不回退宿主或默认 ISA。

**与 1382 的常量边界**

`av-core::platform_io::{linux_sysno,linux_sysno_aarch64}` 保持单源，本案不改。直接 AC 发射器（`console.rs` 598/1388/1666、`platform_io_linux.rs`）目前无条件消费 `linux_sysno`，即 x86-64 目标号表。本案交 `TargetDesc::linux_syscalls()`：按**目标**选表，与构建宿主的 `cfg(target_arch)` 无关；S3b/S3c 接线时以它替换字面引用。

### 2026-12-19 · stage: work（T-02～T-04）

- **提交**　`plan-1385-dev`：实现 `e2ca9f30ee`（8 文件，`crates/native/src/{mn_target,config,cache,emit,linux_support,console,linux_lang}.rs` 与新增 `mn_target_plan1385_tests.rs`）；文档 `d2a299b77a`（SD-01、SD-02 草案）；自查修复 `bae56299e3`（Linux 门拒绝已交付的 Windows 目标，见 T-03）；文档 `34dd18d8d1`。提交号为本案分支变基到 `master 1c41b6b4dc` 之后的值（变基前依次为 `7e1c8e90de`、`93ac2b7d22`、`2018d98493`、`1ab39396c5`，四个提交内容相同、仅父提交变化）；变基与占用见 T-05。

**T-02 · 内部目标描述与兼容映射（V-01、V-02；AC-01、02）**

- `TargetDesc` 是三值封闭描述（`WINDOWS_X86_64`、`LINUX_X86_64`、`LINUX_AARCH64`），每个访问器穷举匹配；只有 `parse`（受检四段 triple）与 `for_target`（旧目标精确映射）两个构造入口，无 `Default`、宿主构造或环境读取。`config.rs` 新增 `MN_TARGET_LINUX_AARCH64`、`MN_ABI_LINUX_AARCH64`（`aapcs64/priv-i32-bool-v1`）、`MN_RUNTIME_TAG_LINUX_AARCH64`。`MnOsTarget` 不变，仅补 `ALL` 与 `desc()`。
- 拒绝分类（统一 `mn.unsupported.target`）：`""`/`host`/`default`/`native`/`local` → HostDefault；截断、多于四段、空白、非 ASCII、超 64 字节 → Malformed；未知 CPU → UnknownArchitecture；已知 CPU 配未受检 OS/环境 → NotAdmitted（含 `x86_64-unknown-linux-musl`、`aarch64-pc-windows-msvc`、`aarch64-unknown-linux-gnu.2.42`）。

**T-03 · 发射前拒绝与 ISA 特性选择（V-02、V-05；AC-02）**

- 能力三级 `TargetStage::{Objects,Executable,Runtime}`，唯一开关 `TargetDesc::support()`；`LINUX_AARCH64` 三级均为 `IdentifiedOnly`。守卫：`isa_builder` → `emit::make_isa_for_target`；`linux_support::emit_linux_support_object_for`（旧函数成为其 `LINUX_X86_64` 特例，x86-64 机器码不会以别的 triple 发出）；`console::console_native_build_elf_for_target`；`linux_lang::build_direct_ac_linux_for_target` 与 `…_project_for_target`（先过 Linux 门，再对每个静态运行库做成员级机器准入，然后才进入原管线）。
- **自查修复（`bae56299e3`）**　首版三处 Linux 门只问“可执行能力已交付”，而 Windows 目标同样已交付——把 `x86_64-pc-windows-msvc` 递给 Linux 门会被放行并做成 Linux 产物（发出 x86-64 `_start` 支持对象、走 ELF 构建）。已改为 `TargetDesc::require_linux_door`：只接纳 `LINUX_X86_64`，识别态目标仍按能力拒绝，Windows 目标因自有 PE 车道被具名拒绝。用例 `plan1385_v02_linux_doors_refuse_the_delivered_windows_target` 钉住；其中同时可见“同为 x86-64 CPU，Linux 目标收 ELF 库、Windows 目标只收 COFF 库”。
- `emit::make_isa_for_level` 改经描述取 ISA：两个旧目标行为不变；唯一差异是构建缺后端时的诊断由 `mn.infra("ISA lookup …")` 变为 `mn.unsupported.target-isa`（含 triple、特性名、阶段），仍不回退。
- `TargetDesc::linux_syscalls()` 按**目标**从 1382 的单源常量取表（x86-64：`WRITE=1`、`MMAP=9`、`MUNMAP=11`、`OPENAT=257`、`CLOSE=3`、`EXIT_GROUP=231`；AArch64 取 `linux_sysno_aarch64`），供 S3b/S3c 替换发射器里的字面引用。

**T-04 · 冷暖键与错误副本（V-03、V-04；AC-03）**

- `CoffMeta::for_unit_elf_target` 由描述给出三条目标轴；`cache::admit_elf_unit_meta` 在**读写存储之前**结算：triple 必须命中介入的 ELF 目标、私有 ABI 与运行时标签必须同属该目标、其 `Objects` 能力必须已交付。错误类别保持 `mn.admit.target`；未受检 triple 的消息与原文相同。`put_unit_elf` 仍不校验载荷格式（1040 的污染负控允许存入、读取时拒绝，未静默改变）。
- 本案未更换任何强制兼容字段：`mn-elf 1` 头格式、键的 11 个分量、分页与摘要均未变，旧产物按原目标可消费，无需清缓存。
- **跨版本证据**：把工作树的 7 个产品文件检出回基线并挂临时探针（源码留 `plan-artifacts/plan-1385/legacy_probe.rs`，未入库），由**基线修订**向独立存储写入真实 x86-64 ELF 单元：`1385-legacy01`，冷编译 3m16s（`-j 4`，机器共享），探针 0.12s；记录 `unit d_main`、`fp plan1385-legacy-1232`、blake3 `4858ce01e68ee67420987d596acbe75ff15d5f13340d7124afbc55858a62ebe8`、1232 字节与 11 分量键。随后以新代码重放 `plan1385_v01_legacy_store_artifact_is_consumed_explicit`（0.112s）：恢复键逐分量等于基线键，恢复内容 blake3 相等，新代码重新发射的对象 blake3 也相同（Cranelift 输出确定）。还原后 8 个文件 SHA-256 与备份逐一相同。

### 2026-12-19 · stage: work（T-05）

- **变基**　施工期间 master 被改写（规划基面 `e305668a70` 不再是祖先），`git rebase master` 至 `1c41b6b4dc`：四个提交原样重放（`git range-diff` 内容相同、仅父提交变化），HEAD `34dd18d8d1c3a2f6436b658133925f1e2789faa8`，专树干净。新旧基面之间除 `docs/` 外只有新增的 `scripts/m35_group_audit.py` 及其测试（PLAN-1393）；`crates/`、`test/`、`tests/`、`stdlib/`、`grammars/`、`experimental/`、`.cargo/`、`.config/`、`Cargo.toml`、`Cargo.lock` 零差异，故编译输入未变，T-02～T-04 的用例结论继续有效，实测数字以下方变基后轮次为准。
- **占用（按测试纪律单列，不计入测试时间）**　15:14 起另有 `lang-1377` 的 release/musl 交叉构建成波运行（`cargo build --release -p ace-av --example ace-linux-stdlib-prep`、`cargo test --target x86_64-unknown-linux-musl --no-run -p ace-native --test linux` 等，单个 rustc 可占 400+ CPU 秒），两次有界等待（各约 9.5 分钟）均未等到窗口；15:22:49 起全机 `rustc`/`nextest`/`link` 归零，15:24:12 以零他人构建启动下方单元轮次，15:25:24 他人构建重新开始。另有 `auto-ui-p274` 一组自 09:35/09:37 挂起的 `cargo test … window2d::` 及其测试进程（3 个 PID，约 8 分钟内仅增 3 CPU 秒），如实记为闲置的陈旧测试进程、不计为竞争负载，未触碰。固定组的准备构建与联合运行由门控脚本 `gated-run.sh` 在每个步骤启动前复查占用（间隔 20 秒两次采样），他人在编译/测试则等待。准备构建限 `-j 4`。15:28–15:44 的门控等待（31 次检查）期间他人构建未断：`lang-1377` 的 musl 交叉构建；`auto-ui-p274` 的挂起进程约 15:31 消失，同一检出改为 `cargo build --release --bin age-2d-studio --bin age-2d-window`；另有临时目录构建 `dsh-cmp-051`。**15:44 用户指示 CPU 与内存占用都较小、可直接进行 1385 测试**；当时实测 CPU 负载 1%、空闲内存 8.8 GB/31.8 GB，全机只剩 `lang-1377` 的一个 musl 交叉构建（`cargo build --target x86_64-unknown-linux-musl -p ace-av-core --bin mn-linux-av-runner`，1 个 rustc）。据此停止门控等待（`1385-g02` 未启动任何步骤），以 `NO_WAIT` 启动 `1385-g03`：每步启动前记一次占用、不等待，准备构建仍限 `-j 4`。
- **固定组首跑与外部干扰（保留，不计为通过执行）**　`1385-g03` 第一次准备（15:45:28–16:10:53，1525s）在 `case-ac-language-parity` 的 `av-providers` 工具处失败：`rustc-LLVM ERROR: IO failure on output stream: no space on device`，当时 D 盘 681G 已用 676G。处置：只删除本案专树自己的增量编译缓存 `target/debug/incremental`（约 8 GB）；此后 D 盘显示 55 GB 可用（其他会话同时在释放）。第二次准备（16:15:38–16:26:06，628s，`-j 2`、关闭增量）exit 0，清单 `prepared/bd9cc549257390b4/prepared.json`（SHA-256 `92e090bb4fbdbebf9ab43bc3b26a39cb5d02d01f517f91a433186362d3e25e0e`）。联合运行（16:26:07–16:29:17，启动时全机无他人构建）两项均 FAIL：`ace-native` 556 执行 / 555 通过 / 1 失败 / 22 跳过（83.2s），失败的是 `conformance shadow_tier::shadow871_core`（`prepared trace support lib missing at …\prepared\7d3d7a933e0aaf18\tools\trace-runtime\ace_trace_runtime.lib`）；`case-ac-language-parity` 执行 636 项检查，631 PASS / 5 ERROR / 348 SKIP（另 2120 项 `not selected (target=ac)` 未运行），5 个 ERROR 都是 `av.parity.1093.*` 的 `ac-direct`（`ac/mir-native-language-v1: infra failure`）。原因是一次外部清理在运行中删除了本案专树 `target` 下的准备产物与构建缓存：`prepared/` 目录 mtime 为 16:27:15，状态目录 `bd9cc…` 与 `trace-runtime` 固定副本目录随即消失，`target` 由 9.3 GB 降到 1.8 GB、`.fingerprint` 清空、只剩 `.exe`，与 `clean-repo-targets-keep-exe.ps1` 的行为签名一致；驱动同时报出租约文件 `active\owner.json` 在运行中被移走。本案 16 条 `plan1385_` 用例在该次联合里全部通过（最慢 0.441s），但整轮不计入通过数。之后启动 `1385-g04` 冷重建重跑：启动门改为资源余量（可用物理内存 ≥4 GB 且系统提交率 ≤85%，间隔 20 秒两次采样；占用照记但不阻断），因为 16:33 实测可用内存仅 863 MB、提交率 84%，此时冷构建可能把系统提交上限耗尽并波及他人构建；构建限 `-j 3`、关闭增量。

**实测（冻结 HEAD `34dd18d8d1`，Windows x86-64，debug/test profile，`-j 3`、关闭增量；单元轮 `1385-g05` 17:19:50–17:25:16，固定组轮 `1385-g04` 16:37:47–17:12:25。更早的单元轮 `1385-g01`（15:24，`-j 4`）为 16/16、0.20s、nextest 0.229s、显式重放 2/2，早于构建缓存被清）**

| 模块 / 范围 | 结果与执行/排除数 | 准备 | 发现 | 运行 | 收尾 | 合计墙钟 |
|---|---|---|---|---|---|---|
| `cargo check --locked -p ace-native --lib`（dev） | exit 0 | 49s（冷 check，含依赖） | — | — | — | 49s |
| `cargo test --locked -p ace-native --lib -- --list` | 列出 52（`plan1385_` 18） | 复用 | <1s | — | — | <1s |
| `cargo test --locked -p ace-native --lib plan1385_ -- --nocapture` | **16 执行 / 16 通过 / 0 失败 / 2 ignored（显式重放，具名排除）** | 168s（构建缓存被外部清理后重建 lib 测试件） | — | 0.19s | — | 168s |
| nextest `test(plan1385_)`（计时） | 16/16，36 skipped | 复用 | — | 0.263s（最慢 0.262s） | — | 2s |
| nextest `--run-ignored only`（两例显式重放） | **2/2**（0.092s、0.196s） | 复用 | — | 0.197s | — | 2s |
| 固定组准备 `cargo t ace-native case-ac-language-parity --prepare-only --timings` | exit 0，2 个 invocation | **1632.2s（冷重建）** | — | — | — | 1633s |
| 联合 `cargo t ace-native case-ac-language-parity --run-prepared <清单> --out …/verify-final` | **exit 0，`gate_passed: true`**。`ace-native`：556 执行 / 556 通过 / 0 失败，22 条 ignored 跳过（含本案 2 条显式重放），3 条 `performance::` 探针按表达式排除。`case-ac-language-parity`：执行 636，636 PASS / 0 FAIL / 348 SKIP，另 2120 项 `not selected (target=ac)` | 复用清单 | 2.1s（nextest 清单内发现）；语料 inventory 未单列 | 59.7s（`ace-native`）+ 109.2s（语言对差） | 未单列 | 176s（驱动 172.5s） |
| Windows PE twin `cargo t ace-native --test-name elf03_windows_twin_real_pe --out …/win-pe` | **exit 0，PASS**（1 执行 / 1 通过） | 复用清单 | 2.3s | 0.410s | — | 14s（驱动 13.9s） |

- **固定组事实（`1385-g04`）**　清单 `target/test-groups/prepared/bd9cc549257390b4/prepared.json`，SHA-256 `8f56a49099afbde20cdf7d29b54251de21d8fd9c544a67b858558539e7e3a2d8`；`source_state` 与 `prepared_source_state` 同为 `bd9cc549257390b4228cba01a48a6be6b02508cadb7ec8e554801bd6013dd749`；`config_sha256 d7fd81e698a39e6c57a9ea58075ad8491e08a13eff0851ec574ea204a0390d10`；rustc 指纹 `1fb10dcd2dd6…`；`debug_tools=false`，即驱动默认模式（与 1371/1373/1374 的终审并集相同；`case` 组不能与 `--debug-tools` 同用）：worker（`av`、`ac`、`mn`、`mn-collections`）为 `test` profile，`abi`（644s）、`a2x`（145s）、`store-gc`（179s）为 release，`text`/`data`/`collections-runtime` 为 `runtime-release`，其余为 debug。`verify-final/results.json` SHA-256 `21140f9cd63254a7efdea4dbc5db4d9d07cba41da7f817687546062686f88f93`。启动时的资源与占用：准备 16:37:47（可用内存 6444 MB、提交率 73%、CPU 73%、他人 rustc 3 个）；联合 17:09:12（9284 MB、64%、CPU 12%、无他人 rustc）；PE twin 17:12:11。联合里 nextest 最大并行 20，峰值 Job 内存 488 MB；`ace-native` 现有最慢用例是 `k02_full_seam_sweep_every_injection_traps_clean_or_completes` 37.3s 与 `audit1027_utf_01` 23.6s（均非本案新增）。本案 16 条 `plan1385_` 在联合里全部通过，最慢 0.614s。
- **Linux 腿（裁定排除，归专用 Linux 环境）**　`ace-native` 组在 Windows 的表达式含 `not test(/(^|::)linux::/)`，且 `--test linux` 目标在 Windows 为空（`#![cfg(all(target_os = "linux", target_arch = "x86_64"))]`）；本案未在 Windows 或 WSL 执行任何 Linux 用例，相关结果不判红、不充 PASS。
- **不计入的两次联合**　① `1385-g03`：见上“固定组首跑与外部干扰”。② `1385-g04/verify`：同一清单上带 `--timings` 的联合，两组均 PASS、`gate_passed=true`，但驱动的 `fixed_cost.summarize` 对含 `case` 组的并集抛 `KeyError: 'suite'`（`scripts/test-governance/fixed_cost.py:63` 取 `item['suite']`，检查行无此键；本案未改 `scripts/`），退出码 2，故不计；去掉 `--timings` 复跑即上表一行。
- **债务候选 D-1385-02（不在本案范围，交固定组驱动 owner）**　`cargo t <含 case-* 的并集> … --timings` 在结果写完之后必然以退出码 2 结束：`fixed_cost.summarize` 读取检查行的 `suite` 键，而 `run_case` 产出的行没有该键。影响：带 `--timings` 的混合并集无法充当“父退出码 0”的门禁。关闭条件：`summarize` 改用检查行既有字段（如 `execution_key` 的 suite 段）并补一条含 `case` 组的 `--timings` 回归。

| 新用例 | 行为与判据 | profile | 实测秒 | 结果 / ≤10s |
|---|---|---|---|---|
| `plan1385_v01_legacy_targets_keep_their_frozen_fields_and_map_exactly` | 两个旧目标的 triple/ABI/运行时/调用约定/入口/退出/格式/机器为字面值，`for_target` 与 `legacy` 互逆，三级均 Delivered | test | 0.010 | 通过 |
| `plan1385_v01_legacy_isa_doors_and_real_objects_are_unchanged` | 真实 ISA 门（triple、`opt_level=none`、`is_pic=false`、Cranelift 默认调用约定）；真实 COFF 单元 `0x8664`、ELF 单元与支持对象 `e_machine` 62；描述路径与旧路径字节相同 | test | 0.120 | 通过 |
| `plan1385_v01_windows_unit_lane_still_round_trips_its_product` | 语言车道单元（Windows 驱动真实缓存的种类）入 A09、重开存储后恢复字节相同；COFF 目标无 ELF meta | test | 0.109 | 通过 |
| `plan1385_v01_legacy_store_artifact_is_consumed_explicit`（显式重放） | 基线修订写入的存储被新代码恢复，键与 blake3 相等 | test | 0.092 | 通过 |
| `plan1385_v02_aarch64_is_identified_and_distinct` | AArch64 三轴、`e_machine` 183、外部 `aapcs64` 与私有 ABI 分列；三目标两两身份不同 | test | 0.007 | 通过 |
| `plan1385_v02_undelivered_stages_are_refused_by_triple_and_stage` | 三级拒绝的消息含 triple、阶段与交付路线 | test | 0.021 | 通过 |
| `plan1385_v02_unknown_or_malformed_requests_are_refused_by_name` | 24 条非法/未知请求各得对应拒绝类别，无一变成默认目标 | test | 0.012 | 通过 |
| `plan1385_v02_emission_doors_refuse_aarch64_before_any_isa_or_object` | ISA 门、支持对象门、console ELF 门拒绝，工作目录零文件 | test | 0.122 | 通过 |
| `plan1385_v02_linux_build_doors_refuse_aarch64_without_outputs` | 单文件与工程门拒绝 `mn.unsupported.target`；哨兵产物字节不变，目录条目数不变 | test | 0.018 | 通过 |
| `plan1385_v02_linux_doors_refuse_the_delivered_windows_target` | 已交付的 Windows 目标在支持对象门、console ELF 门与两个 Linux 构建门均 `mn.unsupported.target`，工作目录零暂存，哨兵产物不变（即使所附运行库对 Linux x86-64 合法） | test | 0.113 | 通过 |
| `plan1385_v02_x86_linux_request_passes_the_gate_into_the_legacy_pipeline` | `LINUX_X86_64` 经新门与旧门结果逐项相同（`Diagnosed mn.unsupported.adapter`，无需链接器） | test | 0.084 | 通过 |
| `plan1385_v04_runtime_library_admission_refuses_foreign_machines` | 异机器成员、整库异构、Windows 库、无对象码、非归档、缺失分别拒绝；Windows 目标只收 COFF；AArch64 在打开文件前拒绝 | test | 0.143 | 通过 |
| `plan1385_v05_target_selection_is_independent_of_the_build_host` | 描述为字面值；号表按目标取自 1382 单源，两 Linux 目标不同，Windows 无 | test | 0.009 | 通过 |
| `plan1385_v05_backend_availability_is_a_build_fact_not_a_permission` | 后端已编入则 ISA 为该 triple；未编入则 `mn.unsupported.target-isa` 含 triple/特性/阶段；AArch64 无论后端是否编入均被能力拒绝 | test | 0.013 | 通过 |
| `plan1385_v03_same_source_x86_a_arm_b_x86_a_keeps_a_and_never_shares_b` | A 冷键＝恢复键；B 键仅三轴不同；B 生产/恢复均拒、B 槽为空；重开后 A 字节相同；Windows meta 干净未命中 | test | 0.161 | 通过 |
| `plan1385_v04_swapped_copies_are_refused_before_consumption_and_the_original_survives` | 换轴 4 例、自洽信封内错件 2 例、陈旧摘要、说谎请求、B 键下 x86 对象均拒；手写正控可恢复；原件存活 | test | 0.262 | 通过 |
| `plan1385_v04_declared_target_never_overrides_the_actual_file` | 审计与真实发布门拒绝 `e_machine` 183，旧产物保留；A10 清单声明他目标被拒 | test | 0.163 | 通过 |
| `plan1385_v04_real_linked_elf_audit_and_publish_explicit`（显式重放） | rust-lld 真实交叉链接 x86-64 静态 ELF 并通过审计；AArch64 请求零暂存；真实产物的错机器副本被发布门拒绝 | test | 0.196 | 通过 |

- **构建事实（用例内记录，不作定值断言）**　本机 `x86` 后端对两个旧目标为 `true`，`arm64` 为 `false`，宿主 `x86_64`，与 T-01 的特性图一致。
- **健康**　`ace-native` 警告 9 条与基线逐条同位置（唯一差异 `cache.rs:372→432` 是行号平移），各 crate 警告计数与基线相同（`ace-av-core` 3、`ace-av` 14、`ace-core` 28、`ace-lowering` 1、`ace-native` 9、`ace-source-query` 1）；`1385-g05` 重录仍为这组计数；`git diff --check 1c41b6b4dc..34dd18d8d1` 干净；rustfmt 差异处数与基线逐文件相同（`config.rs` 5、`emit.rs` 2、`console.rs` 6、`linux_lang.rs` 9，均在基线行），`mn_target.rs`、`cache.rs`、`linux_support.rs` 与测试文件 0 差异；本案新增代码零警告、无调试输出。rustfmt：`mn_target.rs`、`cache.rs`、`linux_support.rs` 与测试文件 0 差异；`linux_lang.rs` 9 处差异全在基线行；`config.rs`/`emit.rs`/`console.rs` 的基线差异均不在本案改动行内。
- **首败与修复（保留）**　`w02` 编译失败 9 处、`w03` 1 处，均在测试文件（`OwnedTargetIsa` 无 `Debug`、漏 `&`、借用冲突等），产品代码一次编译通过。`w04` 12/15：①“超长 triple”实际只有 58 字节（测试构造错）；②三轴全换时准入先比 `abi`（测试预期错，已按真实顺序修正）；③console 单元入 COFF 单元缓存被结构检查拒绝（见下）。`w05` 13/15：①`x86_64-apple-darwin` 只有三段，属截断（测试预期错）；②“陈旧摘要”副本的信封摘要在构造时被按篡改内容重算，结果信封自洽而被正常恢复——该例没有测到声称的东西，已改为保留原件摘要。`w07` 起 15/15。`w11` 15/16：新增的 Windows 目标错门用例里有一句断言写反（断言 Windows 目标接受 ELF 运行库，而准入正确拒绝），产品行为无误，修正断言后 `w12` 16/16。
- **债务候选 D-1385-01（不在本案范围，交 S3b）**　`av::coff_admission::check_coff_relocatable` 不豁免未初始化数据节（`SizeOfRawData>0`、`PointerToRawData=0`）。console 单元各带一个 64 KiB `.bss` 暂存，因此进不了 A09 COFF 单元缓存（`Admit("coff", "section raw-data window overruns the object")`）。现网不受影响：console 车道不缓存单元，Windows 驱动缓存的语言/标量单元无 `.bss`（`diag02`：语言单元仅 `.text`，检查通过）。ELF 检查器跳过 `SHT_NOBITS`，故 ELF console 单元可缓存。关闭条件：出现需要缓存 console 单元的 lanes 时豁免 `IMAGE_SCN_CNT_UNINITIALIZED_DATA` 并补负控。
- **交接**
  - **S3b（PLAN-1390，AArch64 对象）**　①唯一开关是 `TargetDesc::support()`：把 `LINUX_AARCH64` 的 `objects` 翻成 `Delivered` 即解除 `TargetDesc::isa_builder` 与 `emit::make_isa_for_target` 的能力拒绝；`Executable`（S3c/1391）与 `Runtime`（S3d）保持 `IdentifiedOnly`，不要在别处另写能力判断。②后端注册：`ace-native` 的 Cranelift 特性现在只有 default（`host-arch`），交叉生成 AArch64 对象须显式启用 `arm64`，Spark 宿主生成两个旧目标须显式启用 `x86`。缺后端时的既有诊断是 `mn.unsupported.target-isa`（含 triple、特性名、阶段），`TargetDesc::isa_backend_compiled_in()` 与 `isa_feature()` 可直接用于“构建事实”用例。Spark 宿主在 `x86` 特性启用前跑不了 `ace-native` 组里走真实 ISA 的用例（含本案 `plan1385_v01_legacy_isa_doors_and_real_objects_are_unchanged`），该宿主的首跑由 1390 承接。③守卫位置：`mn_target::{TargetDesc::require, require_linux_door, isa_builder, require_runtime_library}`、`emit::make_isa_for_target`、`linux_support::emit_linux_support_object_for`、`console::console_native_build_elf_for_target`、`linux_lang::build_direct_ac_linux_for_target` 与 `…_project_for_target`、`cache::{CoffMeta::for_unit_elf_target, admit_elf_unit_meta}`。新增的 AArch64 发射入口从 `require(TargetStage::Objects)` 起步，并保留 `require_linux_door` 对 Windows 目标的拒绝。④兼容控制：旧入口全部是 `LINUX_X86_64` 特例，字节对照用例是 `plan1385_v01_legacy_isa_doors_and_real_objects_are_unchanged`；`MnOsTarget` 保持封闭，新目标只经 `TargetDesc`（访问器穷举匹配，漏改即编译失败）。⑤缓存：目标轴是键里的 `target`、`abi`、`runtime` 三分量，新增目标沿用 `for_unit_elf_target`，不另建平行键。载荷检查在读取侧：`av::elf_admission::check_elf_relocatable` 仍硬判 `EM_X86_64`，1390 放行 AArch64 对象时须按 `TargetDesc::elf_machine()` 扩展并补错机器负控；COFF 侧见 D-1385-01。
  - **S4（目标感知装载与外部 ABI）**　外部 C ABI 用 `TargetDesc::external_c_abi()`（`win64`/`sysv`/`aapcs64`），私有 ABI 与运行时标签用 `abi_tag()`/`runtime_tag()`，机器码用 `elf_machine()`/`coff_machine()`，不要平行定义 triple。新增目标的做法：`config.rs` 加 triple、ABI、运行时标签三个常量，`TargetId` 加成员。
  - **1382**　`av-core::platform_io::{linux_sysno, linux_sysno_aarch64}` 单源未动，本案只读消费。S3b/S3c 接线时以 `TargetDesc::linux_syscalls()` 替换字面引用：`console.rs` 四处与 `platform_io_linux.rs` 六处 `linux_sysno::{WRITE, MMAP, MUNMAP, OPENAT, CLOSE}`（再变基到含 PLAN-1377 T-13 的 master 后为 `console.rs` 598/1403/1681/1783、`platform_io_linux.rs` 342/562/638/992/1058/1092，其中 `console.rs:1783` 是 1377 新增的 trap 原因写出）；按目标取表，与构建宿主的 `cfg(target_arch)` 无关。
  - **Linux 腿（Windows 裁定排除，归专用 Linux 环境）**　本案改动的 Linux 侧代码（`linux_support.rs`、`linux_lang.rs`、`console.rs` 的 ELF 臂、`cache.rs` 的 A09E 层）不含宿主 `cfg` 分支，已在 Windows 宿主完整编译，但未在 Windows 或 WSL 执行任何 Linux 用例。真实 Linux 执行证据由专用环境在合入后重放：`ace-linux` 组（`linux_elf_1040` 的 elf00–elf06 与 vmem、`console_out_linux_1041`，其中 elf03 是本案 A09E 准入路径的 Linux 孪生）与 `scripts/ace_linux_suite.py --stage hello`/`--stage language`；预期与 1378 收据一致（旧入口是 `LINUX_X86_64` 特例，产物字节不变）。

### 2026-12-19 · stage: work（再变基后的终证据）

- **再变基**　T-05 收尾时 master 已含 PLAN-1377 的 T-12～T-14 修复（`console.rs`、`emit.rs`、`linux_lang.rs`、`driver.rs`、`source_diagnostics.rs`；与本案改动行段不重叠，`git merge-tree` 预检无冲突），因此在独立复审**之前**把分支变基到 `master 383157ddc7`：四个提交经 `git range-diff` 逐个相同、仅父提交变化（`e2ca9f30ee→03faaaa081`、`d2a299b77a→fa39fe0db0`、`bae56299e3→2930f36d7a`、`34dd18d8d1→098d591ca6`），HEAD `098d591ca605073a863649cdef579617d5ca5d06`，专树干净。旧入口签名未变；上游另改了 `scripts/ace_linux_suite.py` 与 `scripts/tests/test_fixed_groups.py`。复审与合并门均落在该 HEAD；master 若再动，按受影响面刷新证据。
- **资源门**　每步启动前间隔 20 秒两次采样，要求可用内存 ≥4 GB 且系统提交率 ≤85%，他人的构建只记录不阻断：各步启动时可用内存 9.9–13.0 GB、提交率 43%–53%、CPU 3%–91%。构建限 `-j 4`、关闭增量。

**终实测（单元轮 `1385-g06` 17:28:39–17:31:31，固定组轮 `1385-g07` 17:31:58–17:39:45；HEAD `098d591ca6`，Windows x86-64，debug/test profile）**

| 模块 / 范围 | 结果与执行/排除数 | 准备 | 发现 | 运行 | 收尾 | 合计墙钟 |
|---|---|---|---|---|---|---|
| `cargo check --locked -p ace-native --lib`（dev） | exit 0 | 14s（含 1377 改动后的重查） | — | — | — | 14s |
| `cargo test --locked -p ace-native --lib -- --list` | 列出 52（`plan1385_` 18） | 复用 | <1s | — | — | 1s |
| `cargo test --locked -p ace-native --lib plan1385_ -- --nocapture` | **16 执行 / 16 通过 / 0 失败 / 2 ignored（显式重放，具名排除）** | 18s（重建 lib 测试件） | — | 0.20s | — | 18s |
| nextest `test(plan1385_)`（计时） | 16/16，36 skipped | 复用 | — | 0.214s（最慢 0.212s） | — | 1s |
| nextest `--run-ignored only`（两例显式重放） | **2/2**（0.127s、0.382s） | 复用 | — | 0.383s | — | 2s |
| 固定组准备 `cargo t ace-native case-ac-language-parity --prepare-only --timings` | exit 0，2 个 invocation | **255.0s**（`a2x` 87s、`abi` 73s、`av-providers` 23s、`cte` 16s，其余各 <7s） | — | — | — | 256s |
| 联合 `cargo t ace-native case-ac-language-parity --run-prepared <清单> --out …/verify` | **exit 0，`gate_passed: true`**。`ace-native`：556 执行 / 556 通过 / 0 失败，22 条 ignored 跳过（含本案 2 条显式重放），3 条 `performance::` 探针按表达式排除。`case-ac-language-parity`：执行 636，636 PASS / 0 FAIL / 348 SKIP，另 2120 项 `not selected (target=ac)` | 复用清单 | 2.0s（nextest 清单内发现）；语料 inventory 未单列 | 53.2s（`ace-native`）+ 85.6s（语言对差） | 未单列 | 144s（驱动 142.4s） |
| Windows PE twin `cargo t ace-native --test-name elf03_windows_twin_real_pe --out …/win-pe` | **exit 0，PASS**（1 执行 / 1 通过） | 复用清单 | 2.3s | 0.291s | — | 13s（驱动 11.2s） |

| 新用例（计时取自 `1385-g06` 的 nextest 与显式重放） | 行为与判据 | profile | 实测秒 | 结果 / ≤10s |
|---|---|---|---|---|
| `plan1385_v01_legacy_targets_keep_their_frozen_fields_and_map_exactly` | 两个旧目标的 triple/ABI/运行时/调用约定/入口/退出/格式/机器为字面值，`for_target` 与 `legacy` 互逆，三级均 Delivered | test | 0.008 | 通过 |
| `plan1385_v01_legacy_isa_doors_and_real_objects_are_unchanged` | 真实 ISA 门（triple、`opt_level=none`、`is_pic=false`、Cranelift 默认调用约定）；真实 COFF 单元 `0x8664`、ELF 单元与支持对象 `e_machine` 62；描述路径与旧路径字节相同 | test | 0.134 | 通过 |
| `plan1385_v01_windows_unit_lane_still_round_trips_its_product` | 语言车道单元（Windows 驱动真实缓存的种类）入 A09、重开存储后恢复字节相同；COFF 目标无 ELF meta | test | 0.123 | 通过 |
| `plan1385_v01_legacy_store_artifact_is_consumed_explicit`（显式重放） | 基线修订写入的存储被新代码恢复，键与 blake3 相等 | test | 0.127 | 通过 |
| `plan1385_v02_aarch64_is_identified_and_distinct` | AArch64 三轴、`e_machine` 183、外部 `aapcs64` 与私有 ABI 分列；三目标两两身份不同 | test | 0.025 | 通过 |
| `plan1385_v02_undelivered_stages_are_refused_by_triple_and_stage` | 三级拒绝的消息含 triple、阶段与交付路线 | test | 0.009 | 通过 |
| `plan1385_v02_unknown_or_malformed_requests_are_refused_by_name` | 24 条非法/未知请求各得对应拒绝类别，无一变成默认目标 | test | 0.016 | 通过 |
| `plan1385_v02_emission_doors_refuse_aarch64_before_any_isa_or_object` | ISA 门、支持对象门、console ELF 门拒绝，工作目录零文件 | test | 0.134 | 通过 |
| `plan1385_v02_linux_build_doors_refuse_aarch64_without_outputs` | 单文件与工程门拒绝 `mn.unsupported.target`；哨兵产物字节不变，目录条目数不变 | test | 0.008 | 通过 |
| `plan1385_v02_linux_doors_refuse_the_delivered_windows_target` | 已交付的 Windows 目标在支持对象门、console ELF 门与两个 Linux 构建门均 `mn.unsupported.target`，工作目录零暂存，哨兵产物不变（即使所附运行库对 Linux x86-64 合法） | test | 0.147 | 通过 |
| `plan1385_v02_x86_linux_request_passes_the_gate_into_the_legacy_pipeline` | `LINUX_X86_64` 经新门与旧门结果逐项相同（`Diagnosed mn.unsupported.adapter`，无需链接器） | test | 0.105 | 通过 |
| `plan1385_v04_runtime_library_admission_refuses_foreign_machines` | 异机器成员、整库异构、Windows 库、无对象码、非归档、缺失分别拒绝；Windows 目标只收 COFF；AArch64 在打开文件前拒绝 | test | 0.134 | 通过 |
| `plan1385_v05_target_selection_is_independent_of_the_build_host` | 描述为字面值；号表按目标取自 1382 单源，两 Linux 目标不同，Windows 无 | test | 0.007 | 通过 |
| `plan1385_v05_backend_availability_is_a_build_fact_not_a_permission` | 后端已编入则 ISA 为该 triple；未编入则 `mn.unsupported.target-isa` 含 triple/特性/阶段；AArch64 无论后端是否编入均被能力拒绝 | test | 0.012 | 通过 |
| `plan1385_v03_same_source_x86_a_arm_b_x86_a_keeps_a_and_never_shares_b` | A 冷键＝恢复键；B 键仅三轴不同；B 生产/恢复均拒、B 槽为空；重开后 A 字节相同；Windows meta 干净未命中 | test | 0.188 | 通过 |
| `plan1385_v04_swapped_copies_are_refused_before_consumption_and_the_original_survives` | 换轴 4 例、自洽信封内错件 2 例、陈旧摘要、说谎请求、B 键下 x86 对象均拒；手写正控可恢复；原件存活 | test | 0.212 | 通过 |
| `plan1385_v04_declared_target_never_overrides_the_actual_file` | 审计与真实发布门拒绝 `e_machine` 183，旧产物保留；A10 清单声明他目标被拒 | test | 0.190 | 通过 |
| `plan1385_v04_real_linked_elf_audit_and_publish_explicit`（显式重放） | rust-lld 真实交叉链接 x86-64 静态 ELF 并通过审计；AArch64 请求零暂存；真实产物的错机器副本被发布门拒绝 | test | 0.382 | 通过 |

- **固定组事实（`1385-g07`）**　清单 `target/test-groups/prepared/fb0909fa605d8b85/prepared.json`，SHA-256 `107faf279410eeb59ced15b89300f3ccc7d36af93a6affd2f225db7b5ac5f784`；`source_state` 与 `prepared_source_state` 同为 `fb0909fa605d8b858d29605eff8e5f0d58ab3dbdfaa1d8401b35f2254f913a7e`；`config_sha256 d7fd81e698a39e6c57a9ea58075ad8491e08a13eff0851ec574ea204a0390d10`；`debug_tools=false`（驱动默认模式，profile 事实同 `1385-g04`）。`verify/results.json` SHA-256 `f4f5bc2360fdd3e90057edfa882edb07af97b10f1db41323f83aac1e12b304e5`。联合里 nextest 最大并行 20，峰值 Job 内存 556 MB；`ace-native` 现有最慢用例 `k02_full_seam_sweep_every_injection_traps_clean_or_completes` 30.5s（非本案新增）。本案 16 条 `plan1385_` 在联合里全部通过，最慢 0.300s。Linux 腿同前：Windows 表达式排除，裁定排除、归专用 Linux 环境。警告各 crate 计数与基线相同（28 / 3 / 1 / 1 / 14 / 9）。
- **与上方证据的关系**　T-05 的 `1385-g04`、`1385-g05` 是 `34dd18d8d1` 上的工作证据；本节的 `1385-g06`、`1385-g07` 是再变基后的终证据，独立复审与合并门（AC-05）以此为据。

2026-12-19 · stage: work · PLAN-1385 r1 · outcome: work-owned AC pass（T-01～T-05 完成；终证据为 HEAD `098d591ca6` 上的 `1385-g06`、`1385-g07`）· next: review（T-06，独立终审 AC-01～04 与 SD-01/02；AC-05 归 T-07）。

### 2026-12-19 · stage: review

2026-12-19 · stage: review · PLAN-1385 r1 · review_scope: final · outcome: pass · next: merge（T-07，AC-05）· reviewer `reviewer-1385`（独立子代理，全新上下文，只读）· 正式记录 [Review](../../reviews/plan-1385.md)，reviewed_commit `e34dfe7721b0181286c525e45f16286cb9089cb4`（专树干净；基面 = master `a69ade3681`；终证据 `1385-g06`/`1385-g07` 产生于 `098d591ca6`，四提交经 range-diff 相同、树仅差计划文件）。

- AC-01～AC-04 独立确认：host 误用零命中、`MnOsTarget` 封闭二值、八个守卫逐个建立“删之必红”归因。复审亲自重放 16 条日常用例（最慢 0.209s）与 2 条显式重放（0.093s、0.199s）全绿，并从原始 JSON 重算 `1385-g07`（`gate_passed=true`，清单 SHA-256 `107faf27…5f784`、`verify/results.json` SHA-256 `f4f5bc23…04e5`），与本文记载逐项一致。
- 无阻断发现。N-01～N-04 非阻断：N-01 规范 SD-01 里 `is_elf()` 的“全仓零调用”已在复审提交之上以仅文档提交 `35acb2c17c` 改为“产品代码零调用”；N-02 本文 T-05 的 rustfmt 计数是变基前基面的值，最终基面上基线自身为 `console.rs` 9、`linux_lang.rs` 10、`emit.rs` 2，本案零新增格式差异；N-03 Linux 腿为裁定排除、归专用 Linux 环境；N-04 D-1385-01、D-1385-02 转 `KNOWN-DEBT-AND-RISKS.md`。
- SD-01、SD-02 成立；`supersedes_spec_components`、`new_spec_components`、`touched_goals` 三项已按复审建议写入 frontmatter。AC-05 归 T-07。

### 2026-12-19 · stage: merge

- **prepared**　复审 `PASS`（reviewed_commit `e34dfe7721`，其上只有一条仅文档提交，即 N-01）。复审之后 master 多次前进，分支逐次变基，五个提交经 `git range-diff` 始终相同。最终冻结并集的落点是基面 `master 78f457c305`、HEAD `c72f966dc9`（单元轮 `1385-g10` 18:08:16–18:12:35，固定组轮 `1385-g11` 18:13:03–18:24:37）。此前一轮 `1385-g08`、`1385-g09`（HEAD `5b4d72fec3`）虽然每步 exit 0，但运行期间 master 合入了改动 `ace-av-core`、`auto-test-cases` 等依赖的提交，故不计，按新基面重跑。
- **landed**　变基到 `master 07db8b0718` 后 HEAD `81f8488cfb9e3cddad6c5a102ee9f9d73e3ddcd7`。相对出证据的 `c72f966dc9`，树差异只有文档和三个新增的独立脚本（`scripts/m35_windows_evidence.py`、`scripts/m35_windows_regression.py` 及其测试），固定组驱动不引用它们，受影响组的代码、依赖、配置与输入未变，因此复用 `1385-g10`、`1385-g11`。主检出以 `git merge --ff-only plan-1385-dev` 快进，交付提交 `81f8488cfb`：`d178838732` 实现、`00164a519a` SD 草案、`59dc7469a9` 自查修复、`f6ab1d108a` SD 更新、`81f8488cfb` 仅文档的复审备注 N-01，共 10 个文件 +2393/−18。
- **AC-05 冻结并集（`1385-g11`，`debug_tools=false`，与 T-05 同一驱动默认模式）**

  | 模块 / 范围 | 结果与执行/排除数 | 准备 | 发现 | 运行 | 合计墙钟 |
  |---|---|---|---|---|---|
  | `cargo check --locked -p ace-native --lib`（`1385-g10`，dev） | exit 0 | 42s | — | — | 42s |
  | `cargo test --locked -p ace-native --lib plan1385_ -- --nocapture`（`1385-g10`） | 16 执行 / 16 通过 / 0 失败 / 2 ignored | 79s（依赖变更后重建） | — | 0.21s | 79s |
  | nextest `test(plan1385_)`、`--run-ignored only`（`1385-g10`） | 16/16（最慢 0.322s）；显式重放 2/2（0.082s、0.197s） | 复用 | — | 0.327s、0.197s | 2s、1s |
  | 固定组准备 `cargo t ace-native case-ac-language-parity --prepare-only --timings` | exit 0，2 个 invocation | 474.4s | — | — | 475s |
  | 联合 `cargo t ace-native case-ac-language-parity --run-prepared <清单>` | **exit 0，`gate_passed: true`**。`ace-native`：556 执行 / 556 通过 / 0 失败，22 条 ignored 跳过，3 条 `performance::` 探针按表达式排除。`case-ac-language-parity`：执行 636，636 PASS / 348 SKIP，另 2120 项 `not selected (target=ac)` | 复用清单 | 1.7s | 58.0s + 92.6s | 156s（驱动 154.1s） |
  | Windows PE twin `cargo t ace-native --test-name elf03_windows_twin_real_pe` | **exit 0，PASS** | 复用清单 | 2.0s | 0.276s | 11s（驱动 9.9s） |

  清单 `target/test-groups/prepared/7ccd8b2c3951aa96/prepared.json`，SHA-256 `98b7b1347a1dbb6ea2b080a92cab30e5d477152878deafc11f8a94a1faff830b`；`verify/results.json` SHA-256 `06605d6d94e8d69c415aced48e4afd7067eb8157314dfaa592cb56c52417c233`；`source_state` 与 `prepared_source_state` 同为 `7ccd8b2c3951aa96afc7fc735f3f3ee8998607bc14ab3d328ca88953386668ac`。联合里本案 16 条 `plan1385_` 全部通过，最慢 0.319s。Linux 腿为裁定排除，归专用 Linux 环境。
- **canonical_verified**　交付提交 `81f8488cfb` 上的文件与 SHA-256：`crates/native/src/mn_target.rs` `fff5d6cf497740555f88d9144cacb5a31242a5b0306b1a8694a16750cb557766`、`crates/native/src/mn_target_plan1385_tests.rs` `067fa1522212adf352b296d2595deab1b15e1f27c5ac5affc51829555f8672a8`、`docs/specs/auto-ac/linux-native-platform.md`（SD-01）`b2661d1b1dd89bb7e04478f3eb48f5a748b781e3dd3f47fb6cebd4e2067e69d8`、`docs/specs/auto-ac/language-native-lane.md`（SD-02）`1d0dd5cf6078c05d87d01ee97cf048aea40de8f5d52fb78f7c009e1ce789ac3f`。SD-01、SD-02 已随交付提交落在规范源；frontmatter 的 `supersedes_spec_components` 即这两个文件，`new_spec_components` 为空，`touched_goals` 为 `v06-m35-s3a` 与 `ac-native-target-identity`。
- **批量回归**　未触发：1385 不是 10 的倍数，也没有具名里程碑；上次批量收据仍是 `docs/plans/.last-batch-regression.json` 的 `last_covered_plan_id: 1373`。
- **债务**　D-1385-01（`check_coff_relocatable` 不豁免 `.bss`）与 D-1385-02（固定组驱动 `--timings` 对含 `case` 组的并集退出码 2）已以 OPEN 记入 [KNOWN-DEBT-AND-RISKS](../KNOWN-DEBT-AND-RISKS.md)。
- **archived**　本文件移入 `docs/plans/archive/`，状态 `archived`；交付报告见 [plan-1385](../../reports/plan-1385.md)，正式复审见 [plan-1385 review](../../reviews/plan-1385.md)；联合排期 S3a 行与归档链接已更新。
- **cleaned**　路径对账：本案命令与日志写过的位置只有三处——材料区 `D:/autostack/plan-artifacts/plan-1385/`、专树组 `D:/autostack/.wt/lang-1385/`（构建缓存在 `auto-lang/target` 内）和驱动留在系统临时目录的 6 个 `fixed-admission-*` 诊断目录（各 9 KB，内容引用本案专树）；没有其他盘符或外部消费根。移除前以 `pwsh -NoProfile -File D:/autostack/wt-guard.ps1` 检查两个工作树，均输出 clean，并确认 `plan-1385-dev` 已是 master 的祖先、两树干净。随后 `git worktree remove` 两个工作树（`auto-lang` 约 12.8 GB 随树删除）、`git branch -d plan-1385-dev`（原 `81f8488cfb`）、`rmdir D:/autostack/.wt/lang-1385`。材料区整目录删除：11450 个文件、10850 个目录、286294819 字节（273.0 MB），删除前复核无链接、无保留件；6 个临时诊断目录一并删除。其余 64 个 `fixed-admission-*` 与 1 个 `tmcase-*` 属其他会话，未触碰。两份登记表均已刷新（`D:/autostack/auto-lang/.retention/policy.json`、`D:/autostack/plan-artifacts/.retention/policy.json`）。没有具名未解决问题持有。

## 10. 待澄清事项

允许增加内部描述和安全拒绝。若必须改变已发布 ABI、默认目标、旧格式或调用方选项，先列生产者与消费者影响，由后端负责人确认迁移。真正 ARM64 输出按 S3b～e 逐步交付。
