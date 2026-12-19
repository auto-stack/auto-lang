---
plan_id: PLAN-1390
status: archived
feature_name: M3.5 S3b · AC Native AArch64 对象生成与重定位验证
author: [Codex]
created_at: 2026-12-18
updated_at: 2026-12-19
plan_revision: 3
supersedes_spec_components: [docs/specs/auto-ac/linux-native-platform.md, docs/specs/auto-ac/mir-native-cache.md]
new_spec_components: []
touched_goals: []
affects: [auto-ac, auto-av, auto-test-case]
current_step: 7
total_steps: 7
---

# [PLAN-1390] M3.5 S3b · AC Native AArch64 对象生成与重定位验证

## 0. 变更摘要

**r3 · Spark 本地验收。** 核 1385 后保留原树，实测 AArch64 对象与目标缓存隔离。 x86 生成、结构和错件测试在本机保留，旧 ELF 实际运行交 [OS-102](../../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md) V-09。无需逐案启动来宾。按[交接模板](../../guides/m35-spark-execution.md#w-handoff)在 §9 登记至 [W2 · 1400](../1400-m35-windows-native-abi-acceptance.md)。本案复审核 Linux 实测、反控和登记完整性。普通 Windows 待验不阻塞本案合入归档，不得标成 Windows 通过。确认影响交付的回归先修复。

**主开发机为 DGX Spark（Linux AArch64）。** 承接 Windows 主办的 1385，交付同一份受检 Auto 源码的 AArch64 ELF64 可重定位对象。先验 ISA、符号、重定位和缓存命中，再交 1391 链接。此次只开放通过验证的对象生成能力。

## 1. 目标

从实际受检 MIR 生成标量函数、跨单元调用与最小控制台调用对象。能把 ARM64、Linux x86-64 和 Windows COFF 分开识别，缓存恢复时拒绝错误 ISA、ABI 和损坏对象。原有可执行路径行为保持，未接入启动对象时 ARM 链接请求明确拒绝。

## 2. 架构方案

沿现有 console 编译、拆单元、函数符号、Cranelift 发射和 ManagedStore 路径传递同一个目标描述。AV 负责验证 MIR 与可复用的对象结构检查。AC 负责目标选择、代码生成、可用性和缓存身份。禁止另建从源码到机器码的第二套语义。

## 3. 技术栈

Rust、Cranelift 0.126.2（以采用锁为准）、target-lexicon、ELF64、readelf、可解码 AArch64 的 objdump。 在 Spark 原生检出实施和调试。Windows 只做适用的 Win64 控制、跨机协调与主检出簿记。OS-102 在集中窗口接 x86-64 回归。禁止在 Windows 或 WSL 运行 Linux 专项。

## 4. 需求分析与背景调查

依据 [v0.6 路线](../../roadmap-v0.6.md#v06-m35)、[Design 83](../../design/83-spark-native-linux-and-arm64.md#ac-native)、[S3b 排期](../../design/strategy/v06-m35-delivery-roadmap.md#s3b)、[规范总览](../../specs/overview.md)和[1385](1385-m35-ac-native-target-identity.md)、[Linux 目标](../../specs/auto-ac/linux-native-platform.md)、[单元缓存](../../specs/auto-ac/mir-native-cache.md)与[Arm ELF 规范](https://github.com/ARM-software/abi-aa/blob/main/aaelf64/aaelf64.rst)。规划依据包括 Windows 的 auto-lang `72fde995d3`、auto-ui `e9ac403a`，另核 Spark 已推的语言仓 `2f8369116f` 和 UI 仓 `8578ada3`。两端尚未在本轮合并。启动前按[第二批交接](../../guides/m35-spark-execution.md#batch2)核实际采用提交、特性、锁及前置材料，按内容处理差异。

[mn_target.rs](../../../crates/native/src/mn_target.rs) 当前只列 WinMsvc 和 LinuxGnu。[emit.rs](../../../crates/native/src/emit.rs) 的 `make_isa_for_level` 已按目标 triple 查 ISA，`emit_console_unit_elf` 仍传 LinuxGnu。[Cargo.toml](../../../crates/native/Cargo.toml) 关闭 autotests，Cranelift 依赖未在此显式选择两个 ISA。锁定版本的特性名是 `arm64` 和 `x86`。实际启用情况以目标构建的特性树为准。Spark 的 1382 只交付 AV 宿主层，没有交付 AC 机器码。

**接手与并行**　T-01 的样本、审计和命令准备可即刻开始。修改公共目标模型前须接 1385 已采用的目标定义、测试和缓存边界。1385 未交时禁止自行约定新枚举或把 LinuxGnu 改成当前机器。可与 UI-272、UI-271 和 1391 的只读调查并行。1390 主写 emit、对象准入及缓存，1391 主写启动、链接和执行。 用户已批准制定计划，分派实施后只在 auto-lang 专树修改本案范围。跨仓只读核验，确需外仓改动时把复现、调用方、修复要求和复验条件交相应负责人。按[写入分工](../../design/strategy/v06-m35-delivery-roadmap.md#writers)协调。

## 5. 详细设计

### 5.1 先核能力与旧调用者

1. 核 1385 的完整提交与实际名称。列 Win64、Linux x86-64 GNU、Linux AArch64 GNU 三行，分别填 triple、对象格式、私有 ABI、运行时标签、调优档、调用约定、缓存模式和发射能力。以 `aarch64-unknown-linux-gnu` 为首个 ARM 目标。识别、能建 ISA、能发对象、能链接四列逐层判断。若 1385 已完成某层，复用其路径与反控。
2. 用 §6 记录 Cargo 特性及实际 ISA 名。按需在现有 crate 最小启用目标后端，核启用前后对两个旧目标构建成本的影响。不得把本机架构或 `is_elf()` 作为 ISA 选择器。后端缺失要输出请求 triple 和失败阶段。保留 1385 未实现链接时的拒绝。
3. 按 [console.rs](../../../crates/native/src/console.rs) 复用 `console_compile`、`console_authorize`、`ace_av::cache::split_units`、`symbols::function_symbol`、`admit_console_unit` 与 `emit_unit_coff_impl` 所在路径。将目标传至签名、函数导入、对象模块和最终字节。保留旧入口的原目标映射。原本在 Linux 使用的 `mn_exit` 及控制台导入交 1391 解析。

### 5.2 固定最小样本与可观察输出

- 标量样本以现有 `fn main() int { return 42 }` 形式进入受检编译，另改为 43。先核独立预期、实际 MIR 和函数符号，再读最终对象对应符号范围的代码或常量变化。排除仅因临时路径或调试节不同造成的摘要变化。执行值由 1391 再证。
- 选一个真实调用另一个 Auto 函数的源，保留未内联的跨单元调用。检查调用方、被调方的定义与未定义项、可执行节、重定位引用的符号、偏移与 addend。若优化消除了调用，换用已能观察该导入的等价受检样本，不按零条重定位通过。另以 [linux_hello.at](../../../crates/native/tests/cases/linux_hello.at) 核控制台导入。记录进入目标代码的具体符号，避免硬编码易变的辅助符号名。
- 核 ELF64、小端、ET_REL、EM_AARCH64=183。对每种实际出现的指令或数据重定位按 Arm 规范核类型、符号索引、节范围和对齐。区分直接调用、间接地址装载和数据访问，不要求每个后端都生成同一个 opcode。独立工具反汇编至少覆盖所测函数和一处跨函数引用。拒绝 x86 机器类型 62、COFF、损坏节表和越界重定位。用仅改头的错件验证不能靠头字段验完载荷；不宣称可识别任意机器码伪装。

### 5.3 缓存恢复与交接

[cache.rs](../../../crates/native/src/cache.rs) 的 `CoffMeta::for_unit_elf`、`put_unit_elf`、`elf_unit_key`、`get_unit_elf` 和 [elf_admission.rs](../../../crates/av/src/elf_admission.rs) 的 `check_elf_relocatable` 可见旧 x86 假设。沿 1385 的字段增加带预期目标的校验，保留原入口只接受 x86。对生产、入库、恢复分别标出拒绝点，保留原尺寸预算、内容哈希和错误类别。不要将旧负控中允许存入、读取时拒绝的行为静默改变。

在独立空库跑同源 A(x86)→B(ARM)→A，关闭再重开。核三次真实命中/未命中、恢复对象与独立原件。另用同源交换两种对象、错版本、改摘要和结构损坏副本，至少有一例让外层摘要自洽，确实到达内部准入。失败不覆盖良品。测试覆盖参照 [1040 旧样本](../../../crates/native/tests/cases/linux_elf_1040.rs) 的 `elf03_cross_target_cache_identity_and_restore_admission`。

拟新增 `crates/native/tests/spark_object_1390.rs` 与显式 `[[test]]`。按实际目标注册，保留原 `tests/linux.rs` 的 x86 限定。测试读取本轮 `M35_OBJECT_OUT` 时输出可核对副本，不设时使用受控临时目录。列源摘要、目标、ABI、单元、预期导入、产物与缓存键。1391 按正式提交重制，不长期引用本案目录。

**下游交接**　交 [1391](../1391-m35-ac-aarch64-startup-and-elf.md) 已采用目标选择 API、最小样本、导入清单、重定位与重建命令。交 S3d 明确未开放的运行时功能。 采用后同步[本案排期](../../design/strategy/v06-m35-delivery-roadmap.md#s3b)的实际版本、状态与归档入口。

### 规范增量

以下为拟沉淀内容，review 按实际交付核定前置元数据。没有合同变化时在 §9 写原因。保留原平台已有约束。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/linux-native-platform.md` | x86 对象 → 增加 AArch64 ET_REL 范围和缺能力拒绝 | 分离对象和可执行能力 | AC-01、AC-02 |
| SD-02 | modify | `docs/specs/auto-ac/mir-native-cache.md` | ELF x86 恢复 → 按目标和身份验收对象 | 阻止错误平台复用 | AC-03 |

## 6. 测试设计

**执行进度见 §8、§9。** 现有前置结果只证明已签范围。work 核同源正反控，review 独立抽查，merge 在冻结提交验证受影响并集。按机器和路径分别列发现、执行、忽略、未执行、首败、重放与耗时，不用进程退出码代替业务结果。

| ID | 输入和路径 | 可独立判断的结果 | 验收 |
|---|---|---|---|
| V-01 | 沿 1385 请求三目标与不存在的 ISA | 明确选中目标，错组合提前拒绝，旧默认不改变 | AC-01 |
| V-02 | 受检 42 和 43，另用原语义拒绝样本 | 实际 ISA 和符号可追，值变化进入目标代码，拒绝源没有产物 | AC-01 |
| V-03 | 多函数和 Hello 实际对象 | ET_REL 183、跨单元引用与目标符号匹配，独立工具同意 | AC-02 |
| V-04 | 错机型、错节或坏重定位、旧 COFF | 分别命中预期拒绝层，无假成功、无发布 | AC-02 |
| V-05 | 同源 A/B/A、冷库、重开、载荷互换 | 目标分离，原件可恢复，错件受拒且可恢复良品 | AC-03 |
| V-06 | 原 x86 ELF 对照、Win64 交接与 ARM 链接边界 | 本机核 x86 对象结构、隔离与既有拒绝。交 OS-102 运行清单和 W2 旧目标样本。未就绪时不偷跑 x86，不产生假 ELF。若 1391 已接入则按其能力复核 | AC-03 |

### 操作顺序

在 auto-lang 本案专树根、原生 Spark Bash 中按[指南 §1](../../guides/m35-spark-execution.md)设 `PLAN_NO=1390`、登记的 `M35_SCOPE` 与全新 `RUN_ID`，初始化 `P` 和 `run_m35`。先读 §4 核条件。下列标为拟增的入口仅在相应任务实现后使用。入口名字有变时同步实际命令。一次运行一份输出。

```bash
run_m35 rev git rev-parse HEAD
run_m35 tool rustc -vV
run_m35 tree cargo tree --locked -p ace-native -e features -i cranelift-codegen
run_m35 owners rg -n 'LinuxGnu|make_isa_for_level|emit_console_unit_elf|check_elf_relocatable|elf_unit_key' crates/native/src crates/av/src
run_m35 lib cargo check --locked -p ace-native --lib
```

T-02 注册后执行下段。指定带跨单元引用的真实调用方副本为 `caller.o`。若采用其他文件名，按本轮索引核实，禁止抓取上次产物。

```bash
run_m35 list cargo test --locked -p ace-native --test spark_object_1390 -- --list
run_m35 verify env M35_OBJECT_OUT="$P/objects" cargo test --locked -p ace-native --test spark_object_1390 -- --nocapture
run_m35 headers readelf -hW -SW -sW -rW "$P/objects/caller.o"
run_m35 disasm objdump -dr "$P/objects/caller.o"
```

若本机 objdump 不支持对应架构，使用已安装且可核身份的等价工具。核发现数、非零真实执行、实际入口和错件拒绝原因。补跑 1385 同目标测试。涉及共享 ELF 准入时覆盖受影响的 AV 恢复路径。W2 在 Windows 集中核 `ace-native`、`case-ac-language-parity` 和适用的 `ace-av`，旧 x86 ELF 的执行结果由 OS-102 集中复核。

按[指南 §2](../../guides/m35-spark-execution.md#groups)核实际适用组。保持 ace-linux 的原 x86-64 边界。若需新增 Spark 固定组，先与当前驱动负责人对接并证明实际发现。 与 1380 性能计量及其他大编译错峰，不把完整压力套件加入每案。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、V-02 证明受检源和指定 ISA 贯穿生产端，旧调用未退化。 |
| AC-02 | work | V-03、V-04 真实对象、符号和重定位可独立检查，错件按层拒绝。 |
| AC-03 | work | V-05、06 真实缓存恢复可追，旧对象与链接边界本机已核，W2 和 OS-102 复验清单齐全。 |
| AC-04 | review | 复审独立解码一处调用与重定位，重跑错对象恢复，核没有从宿主偷选 ISA。 |
| AC-05 | merge | 冻结后交可复建对象样本和能力说明，适用 Linux 消费者结果齐备，Windows 结果由 W2 独立签收。 |

## 8. 执行步骤

一案一树，预定 `plan-1390-dev`。在 Spark 使用已关联的本案分组专树，沿用实际同级依赖和原生路径。Windows 分组映射为 `D:/autostack/.wt/lang-1390/auto-lang`，不另建并写的第二份实现。主检出维护计划。登记 `D:/autostack/plan-artifacts/plan-1390/` 和 Spark 本案材料目录，分仓、机器与轮次留存。禁止在树内建立链接。任务系统沿用下列 ID。

- [x] T-01 · work · 先核 1385 和当前源码差异，列 ISA、旧接口、符号与缓存矩阵，准备 V-01、AC-01。
- [x] T-02 · work · 接 T-01 与 1385 交付。接通目标参数并注册专测，跑 V-01、V-02，核 AC-01。
- [x] T-03 · work · 接 T-02。核跨单元与控制台对象、独立反汇编及结构反例，跑 V-03、V-04、AC-02，先交 1391 接口。
- [x] T-04 · work · 接 T-03。接通目标缓存与恢复，验证 V-05 和错件重放，复查旧入口。
- [x] T-05 · work · 接 T-04。做 V-06 及固定组覆盖，交 OS-102 旧 ELF、1040 对照与预期，登记 W2 的旧 COFF、错目标拒绝和冷暖缓存用例，核 AC-03，交 1391 采用版本和可复建样本。
- [x] T-06 · review · 接 T-01～T-05。独立核对 AC-01～AC-04、实际入口与消费者、负控、未验项、警告和 SD-01、SD-02，失败退回相应工作项，补 §9 记录。
- [x] T-07 · merge · 接 T-06，按 AC-05 在冻结版本核验证并集、主线身份与交接，沉淀规范，更新链接、归档并核两端材料和工作树守卫。本案编号为十的倍数。按本仓适用的批量台账查覆盖与到期条件，交主检出单实例错峰办理。Spark 定向验证不能冒充 Windows 全批。

## 9. 复审记录

2026-12-18 · stage: new · PLAN-1390 r1 · outcome: pass · next: work（T-01 可先做，目标接线等 Windows 的 1385）。用户批准 M3.5 第二批四案。规划依据见 §4 及 Design 83 r4。本轮只核文档、入口与依赖，没有执行产品测试或签收前置以外的结果。后续按 T/V/AC 记录采用提交、原始命令、退出、关键观测、未验和下一步。

### 2026-12-19 · stage: work · r1 · T-01 接手

- Spark 由 Codex 单写。主线基面 `06fdcffbacece0348f0d71cf4183ad4799c82a46`，原计划 SHA-256 `95f77a7b36d3ac707dd9f947df697d9acfb34358c606b439e805fe0c7d5370d9`，计划树 `~/.codex/worktrees/lang-1390/auto-lang`（`plan-1390-dev`），材料登记 `~/autostack/plan-artifacts/plan-1390/auto-lang`。接手前无同案树、分支或在途材料。
- 本地 1385 为 drafting。首次核对 origin/master `990598d3f4bfedb6543d202695719d9bd3298ea2` 有 1385 终审记录，尚无对应源码。终审 `e34dfe7721b0181286c525e45f16286cb9089cb4` 与等价前版 `098d591ca605073a863649cdef579617d5ca5d06` 均返回 `upload-pack: not our ref`。按 §4 先做独立准备，公共接线须等实物。

**同步补记**　Windows 主线已合入 1385（原实现树 `81f8488cfb`，归档 `a424a82cb6`）。保留 Spark 实施树，按相应主线版本核目标、拒绝测试和缓存边界后再做 T-02。原 T-01 接手记录保留，不代表已经勾选。

2026-12-19 · stage: new · PLAN-1390 r2 · outcome: pass · next: work（按 §8 首个未完成项继续）。用户批准集中验收。保留 1385 采用前置、Spark 对象验证和 Aunix 原 x86 回归，PE/COFF、Win64 ISA 和缓存检查归 W2。 此修订取代旧记录中等待普通 Windows 回执的条件，原有实测、首败和回执请求保留，不代勾任何步骤。合入前在此记录来源提交、影响面、检查名、目标、独立预期、回退及接收计划 [W2 · 1400](../1400-m35-windows-native-abi-acceptance.md)。

2026-12-19 · stage: new · PLAN-1390 r3 · outcome: pass · next: work / 原树 T-01 核输入后续做。按用户批准的 M3.5 路线 r16 修订。Spark 核对象、启动或缓存的本机义务。旧 x64 运行转 OS-102，W2 保留 Win64。旧回执仅在输入等价时复用。 保留原状态、已验范围与历史记录。此处只评审计划，不计产品实测。

### 2026-12-19 · work · r3 · T-01 完成

- 同一实施树 `plan-1390-dev@b724004c3c145cb184e2cbba5cba70b62b3ed55f` 已包含 1385 的 `81f8488cfb`。与其目标模型、发射器、缓存、专测无差异。依赖 auto-down `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`，Cargo.lock SHA256 `f5eecabe5c8764389f3123f00075d90bfb179ea9ad05818eb841aaf3ba2024c1`。Spark aarch64，rustc 1.100.1。按主线 r3 继续，未新建实施树。
- 目标矩阵按 [三目标身份](../../specs/auto-ac/linux-native-platform.md) 复核。Windows x86-64 走 WindowsFastcall、COFF 8664、A09；Linux x86-64 与 ARM64 由各自 ISA 选择 SystemV，ELF 62/183、A09E，Linux runtime 标签相同，triple 和 private ABI 分开。均使用 opt=none、pic=false、cpu=baseline。旧 LinuxGnu 固定 x86。ARM 在基线三个阶段均拒绝。
- cargo t --list 和 Native/AV/Spark platform-io --select-only 各 0.09s，未计作执行。cargo tree --locked -p ace-native -e features -i cranelift-codegen 0.18s，仅 host-arch 等默认特性。cargo check --locked -p ace-native --lib 5.53s。显式加 cranelift-codegen/x86 跑 cargo test --locked -p ace-native --lib plan1385（准备 29.52s，整命令 0.32s，执行 0.16s，16 通过，2 显式重放忽略，38 过滤，发现/清理未分计），均 exit 0。
- 复核前轮只读样本和探针（非本轮产品实测）。42/43、helper(14) 和 linux_hello.at 覆盖立即数、跨单元导入、只读数据和 BSS。锁定 0.126.2 的近数据引用触发不支持的 Aarch64AdrPrelPgHi21，远地址形式保持原 flags，生成 ABS64。旧恢复曾误收坏 RELA 的 offset、type 和符号索引，列入 V-04/05 永久反控。T-02 接显式描述，不开放 ARM 链接。

### 2026-12-19 · work · r3 · T-02～04 · V-01～05

- 代码 `beb9d0a24` 变基到已交 1397 的 `3039b7269`，range-diff 等价为 `4696fd47366be364a5aedc334f030f782b3d8bc0`。8 个文件，未改依赖锁、测试驱动或 1397 制备脚本。以下新基面重放覆盖依赖变化。
- **T-02，AC-01**。Spark 的 `ace-native` 同时启用 Cranelift arm64 与 x86（复核特性树 0.15s），x86 宿主的依赖选择不变。沿原受检入口传 TargetDesc，用请求的 ISA 决定私有签名调用约定。新门仅接受 ELF。拒绝未知 triple、错误返回类型与未授权 stdout。42、43 实际生成 52800540 和 52800560，函数均以 d65f03c0 返回。
- **T-03，AC-02**。首轮 3/3（准备 11.09s，测试 0.27s），后续 5/5（6.36s、发现 0.15s、0.68s）。按 §6 运行 readelf、objdump。五份 EM_AARCH64=183 的小端 ET_REL。调用者 d_main 的 0xc 为 58000042、0x10 为 14000003、0x14 为 ABS64 符号 3、0x1c 为 d63f0040，对应 LDR、跳过文字池、BLR x2。符号 `ac8.d0c0be5f3e2a5afe.d_helper` 由另一单元定义。helper 0x38 引用 mn_exit，Hello 0x10/24/5c/84 引用只读数据、BSS、mn_console_write、mn_exit，6 处 addend 均 0。各按 4 字节指令对齐检查 8 字节窗口。未链接 ARM。
- **T-04，V-05**。真实 ManagedStore 同源 A(x86)→B(ARM)→A 两次冷缺、分键写入、A 命中、重开双命中，ABI 交换及坏写拒绝后原件仍在。两种对象均注入换机、只改头、COFF、坏节表、越界 offset、异架构类型、越界符号、改出口，ARM 加错对齐和 addend，共 18 个自洽摘要错件，另各核过期 schema 与错误摘要。ARM 写前检查且直接注入验证恢复，旧 x86 保留污染副本入库、读时拒绝。
- **首败与平台界限**。首次整个 `cargo test --locked -p ace-native --lib` 0.48s，53 PASS、2 原 ignore、1 FAIL。唯一失败 `closures_incremental::tests::audit1027_utf_02` 在源码 Windows SDK um 断言停止，保留原测试并交 W2，Spark 用显式 --skip 同名项复跑 53/53（0.42s）。原 ignore 的 x86 ELF 实链发布专项用本机 rust-lld 23.1.5 的 GNU 模式独立重放通过，不在 ARM 执行该产物。
- **同版回放**。在上述 4696fd473 上 `cargo test --locked -p ace-native --lib --test spark_object_1390` --no-run 8.61s，-- --list 0.15s，指定 M35_OBJECT_OUT 和 --test-threads=3 --skip 上述 Windows 项，1.11s（库 0.33s、专测 0.64s），53+5 通过，原忽略 2，过滤 1。实链专项 --ignored 另 1/1（0.26s）。专测 nextest --no-capture 1.51s，执行 1.085s。5 项依次为 checked_scalar 0.117、corrupt_objects 0.667、explicit_isa 0.089、imported_helper 0.088、same_source 0.123 秒，均含子项清理。前后五个对象 SHA-256 完全相同，caller 为 `07d81a8b7979aec22f20003de3bb0bd3c1b6a618c080cbda12e99ac810798bb3`。读头、反汇编和摘要三命令各低于计时分辨率 0.01s。

### 2026-12-19 · work · r3 · T-05 与修复复测

- **初查发现及修复**。在 `4696fd473` 完成平台组（准备 81.55s，整命令 51.44s，12/12、4/4）后，交叉检查提出 ELF 节名、对齐及调用位置不足。用同一 caller.o 独立逐个改 0x3e 的索引为 0xffff、0x1f0 为 5、0x138 为 283、0x1c0 为 0xffffffff。原检查器四次误收，探针 exit 101。修复 `ba3fd2ff4`，重放四者各按索引、对齐、CALL26 位置、节名偏移拒绝，原件通过，exit 0。探针编译 0.15/0.16s，运行各 <0.01s。重签错件扩至 25 个（ARM 14，x86 11），另 4 项版本与摘要。补充注释后冻结 `d57dd7dada7c1fabfc10ff8eb88a1c6ab8dd1fdc`。
- **V-05/06**。用本案 T-01 阶段旧库副本实测，`cargo build --locked -p ace-native --lib --message-format=json` 7.75s，探针编译 3.09s、运行 0.11s。相同 CALL 源、d_main、原 blake3 键打开旧库，824 B 旧件与新发射完全相同，blake3 `a88d8a58492b932a7c8f5765531891de3b857f8ed3f2e6c43fd0e31862d203b8`。五个旧坏库分别拒 machine、section、offset、type、sym。额外重放不计为 1385 那份指定旧库测试。
- **最终测试**。前述同一命令集合，库与目标准备 5.42s，发现 0.16s，整命令 1.29s，库 53/53（0.30s），2 ignore、1 Windows 过滤，专测 5/5（0.84s）。x86 实链专项 1/1（0.27s，执行 0.12s）。nextest 新例依上序分别 0.101/0.806/0.090/0.103/0.122s，执行 1.223s、总 1.66s。对象及 5 份索引与修复前逐字节相同。原始失败保持上列分类。
- `cargo t ace-spark-platform-io ace-spark-av` 分 --select-only、--prepare-only --out、--run-prepared --out，分别 0.06/15.92/51.58s。选择清单与首轮相同。真实两次 nextest 调用 12/12（2.257s）、4/4（48.288s），排除、漏执行及错误均 0，子项验证和 gate_passed 均真，results.json SHA256 `5f8ed4319fae347b575437c1b267c699cff4b50955e9f4a22358f1250cdda388`。包含 AV 控制台与 x86 常量隔离、错 worker、A/B/A 与多文件。全机进程核空闲后启动，统一门独占等待 0s，组内发现及清理未另分计。共享改动限 ELF 单元，不涉及 A2R、标准库或性能样本。完整 Windows 组交 W2。

### 里程碑双端交接 · M3.5 · auto-lang · PLAN-1390 r3

- **1391 / S3c**。在合入版本的 Spark 运行 `M35_OBJECT_OUT="$P/objects" cargo test --locked -p ace-native --test spark_object_1390`。依次用 §6 两条 binutils 命令复查。生产入口为 console_compile、console_authorize、split_units、`emit_console_unit_elf_for_target(TargetDesc::LINUX_AARCH64, &unit)`。每份 .json 含源和对象 blake3、目标/ABI、导出、预期导入及 A09E 组成。1391 接显式 aarch64-unknown-linux-gnu、mn_exit、mn_console_write、非 PIC ABS64 和上述五件，不消费本案临时路径。启动、链接、运行时尚未交付。
- **1390-W2 · 1400**。冻结版本另验 Windows 原生 `cargo t ace-native case-ac-language-parity` 和受影响 ace-av（含准备阶段）。保留 x64 COFF 8664、WindowsFastcall、A09 冷暖命中、错目标与错格式拒绝，须验 audit1027_utf_02 的 SDK 路径，本机未签。原入口未删除。更换目标特性、依赖或缓存格式须按消费者重验。
- **1390-A-ELF · OS-102 V-09**。在 Aunix x64 重建并执行旧 1040 的 elf03_twin，预期退出 7，stdout 为 twin 加 LF，stderr 为空，x86 ELF 静态且无未定义符号。保留同程序 COFF 不串槽、污染读拒绝、恢复原件的对照。Spark 通过 x86 实链、审计、坏件发布前拒绝及恢复，未在 ARM 运行 x86 ELF。异常时停止采用新产物，恢复原 1385 的 x86 入口和独立良库。两端兼容检查待集中复验。
- stage: work · outcome: pass · T-01～05、AC-01～03 完成。进入独立复审。

### 2026-12-19 · stage: review · final · r3 · pass

T-06、AC-01～04。独立复核目标选择、生产入口、符号解码、错件及旧库，1397 Agent 交叉复核实现与执行回执。四个新增反例已证红转绿，未见未批准的延后或绕过。冻结 d57dd7dad，文档专交 c61dd4f66、3bb0aabe7。见[正式复审](../../reviews/plan-1390.md)。SD-01、02 落现有组件，无新组件或目标 ID。T-07 核合入身份、引用和清理。

### 2026-12-19 · stage: merge · T-07 · 已合入归档

- 经 Linux 守卫预检后变基至 `06627f771`。git range-diff 5/5 等价，按顺序 4696fd473、ba3fd2ff4、d57dd7dad、c61dd4f66、3bb0aabe7 对应 d001dcf2d、51c52e5a6、e9ad6665e、2c254a9a1、993cb35f2。git merge --ff-only 实际交付 `993cb35f220d9b80fcd5232496344c99254f3033`。原冻结点至落地仅文档差异，测试组、锁、实现及所用样本无变化，复用最终门。主检出比对 SD-01、SD-02 与复审文件内容逐字节相同，摘要前缀 da06556ad44f、0f6ce42dffcf、02175b1cdad3。见[交付报告](../../reports/plan-1390.md)。
- AC-05 交接同版五件及入口，未签 Windows 或 Aunix 执行。上次批量覆盖 `f9486f370d8944e70cfc6c3b94907d8dddef64d9`。1370 已有收据，1380、1390 十号触发归 Windows 主检出单实例合并调度 `cargo t all`，见[固定组归属](../../specs/auto-test-case/fixed-regression-baseline-and-ownership.md)。本机未跑 Windows 全批，未推进批量指针。M3.5 未整体签收。

### 2026-12-19 · stage: merge · cleaned · 7/7

归档 `d33b8860b`。按用户明确批准的 Spark Linux 等价守卫，核主线祖先、真实路径、父链、专树 clean、注册归属、挂载、全深度链接和同用户占用。scripts/check-junctions.sh、find -type l 均 clean。可读进程无关联，受保护项仅 systemd、sshd、ssh-agent、sd-pam、sd_espeak-ng-mb。未在 Windows 或来宾建立本案专树、包或安装副本。

- 移除 `~/.codex/worktrees/lang-1390/auto-lang` 40,365 文件 / 14,620,548,913 逻辑字节（2.816s）。含 target 25,367 / 14,053,522,941，驱动 target 69 / 12,050,518，两处脚本缓存 10 / 195,016。旧库测试 collections_artifacts、link_driver 固定在本专树 docs/plans/attachments/889 产生的 8 个 packed 或 publish-rollback 测试目录共 76 / 2,327,644，已核来源，随树删除，未入库。
- 移除同组 auto-down 1,376 / 27,489,545（0.027s）、合入分支和空组。登记的 `~/autostack/plan-artifacts/plan-1390` 含初始探针及 r3 运行目录合计 768 / 1,685,944,278（0.294s）已删除。核 Git 工作树列表、分支、目录均无残留，已更新保留登记，零持有。332 个本地文档引用及锚点校验 0.016s，无缺失。OS-102 指向本归档的链接在 auto-os `7a2c08b` 更新。

## 10. 待澄清事项

1385 若未交目标合同，保留基线清点和样本，交 1385 负责人明确兼容入口后接线。缺反汇编工具交 Spark 环境负责人处理。禁止用只改 ELF 头、纯手写对象或 A2R 编译结果代替直接 AC 发射。
