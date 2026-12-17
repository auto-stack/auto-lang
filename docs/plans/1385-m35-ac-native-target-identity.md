---
plan_id: PLAN-1385
status: drafting
feature_name: M3.5 S3a · AC Native 目标、ABI 与缓存隔离
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-17
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac, auto-test-case]
current_step: 0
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

Rust、Cranelift 0.126、对象文件与缓存身份、Win64 PE、Linux ELF。可先在 Windows 做目标模型测试。 [执行指南](../guides/m35-spark-execution.md)给出证据目录和命令包装。所有拟增入口在完成对应任务前保持未执行。

## 4. 需求分析与背景调查

依据 [v0.6 总路线](../roadmap-v0.6.md#v06-m35)、[Design 83](../design/83-spark-native-linux-and-arm64.md#native)、[S3a 排期](../design/strategy/v06-m35-delivery-roadmap.md#s3a)、[规范总览](../specs/overview.md)和[AC Linux 合同](../specs/auto-ac/linux-native-platform.md)、[直接原生语言路径](../specs/auto-ac/language-native-lane.md)。规划基面 auto-lang `b18d7d97e5`，采用时重新核对。

`MnOsTarget` 目前仅 WinMsvc 与 LinuxGnu，后者使用 `MN_TARGET_LINUX` 对应 x86_64-unknown-linux-gnu。`is_elf`、`call_conv`、`link_entry` 和 `runtime_tag` 各有不同语义。现有 `linux_support.rs` 是手工 x86-64 对象，不能作为 ARM64 入口。Cargo 显式特性与构建机默认 ISA 需对照实际依赖图。

**接手条件**　可先核旧目标。与 1382 约定常量边界，主写目标模型与选择入口。与 1371、1372、1374 冲突的 native 降层文件先等待写入权释放。无需等待 ARM64 代码生成完整。 按[共享文件分工](../design/strategy/v06-m35-delivery-roadmap.md#writers)交接。用户已批准规划，实施分派后仅改 auto-lang 本案范围。外仓依赖按实际采用提交只读核对，需改动时交责任仓。

## 5. 详细设计

### 5.1 先固定旧合同

记录两个旧目标的 triple、私有 ABI 标记、运行时标记、调用约定、入口与退出函数，追到 `build_direct_ac_linux`、`build_direct_ac_linux_project`、`make_isa_for_level` 及缓存查找。查 `LinuxGnu`、`is_elf()` 和全部硬编码 X86_64，分为平台选择、架构选择与文件格式判断。不能用 ELF 等价于 x86 或用 Linux 等价于同一种外部调用规则。

拟增内部目标描述，职责是从受检参数解析 OS/CPU/ABI、对象格式和运行时策略。保留原类型入口的精确映射与已发布默认行为。Linux ARM64 首个目标为 `aarch64-unknown-linux-gnu`，外部 AAPCS64 与私有 ABI 分列。对未知组合、截断三元组、误用 host 默认值和不兼容运行库先拒绝。避免仅在枚举新增成员后让旧通配分支吞入 ARM。

### 5.2 分清识别目标与可以交付

拟在 `mn_target.rs` 旁增加 `plan1385_` 单测，测试只读能力与实现可用性的区别。保留原两个目标生成路径，在已识别但未实现的 ARM 输出入口返回既有结构化错误类别和明确原因。核无 x86 对象、无假成功、无覆盖旧包；不得仅更换 triple 后调用 `emit_linux_support_object`。新增 CLI 选项不是前置，先用真实内部受检入口验证。

从 `crates/native/Cargo.toml` 到 Cranelift 特性图，分别记录本机 ARM、交叉 x86 构建需要的后端。指定 ISA 不存在时应诊断而不是回退。S3a 只承担目标准入、身份和通路保护，不把可创建的 ISA 当成已能生成可执行文件。

### 5.3 可被错误实现击中的缓存控制

同一输入跑 x86 A → ARM B → x86 A。核 A 目标键稳定，B 与 A 不同，B 拒绝后原 A 仍可用。交换同源目标对象头、运行时标签和目标描述的隔离副本，必须在消费前被拦。分别验证冷键与恢复键，不能只比 enum 字符串。若目标尚不能写 B 对象，从真实缓存键函数和旧 A 的错误请求做反控。保持目标无关的前端事实可共享。更换强制兼容字段时明确旧版本失效与重建，禁止全局清缓存。

**下游交接**　给 S3b 交字段定义、原生与交叉目标矩阵、守卫位置和兼容控制。向 1382 与 S4 交目标常量及 ABI 选择方式，避免平行定义。 合入后同步[联合排期](../design/strategy/v06-m35-delivery-roadmap.md#s3a)的状态、提交和归档入口。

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

在获准的 Spark 原生 Bash 会话、本案专树根目录，先按[指南 §1](../guides/m35-spark-execution.md)设置已登记的 `M35_SCOPE`、`PLAN_NO=1385` 与新一轮 `RUN_ID`，执行初始化段定义 `P` 和 `run_m35`。命令用于原生依赖图检查。先在 Windows 时使用下方单独的 Windows 控制。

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

按[指南 §2](../guides/m35-spark-execution.md#groups)核本次适用固定组。原生入口未就绪时保留诊断，不用选组或编译成功代替实跑。 Windows 只验自身与获准交叉制备，不在 Windows 或 WSL 执行 Linux 用例。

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

- [ ] T-01 · work · 建双目标字段与调用图，确认 1382 共享常量职责（V-01、05，AC-01、02）。
- [ ] T-02 · work · 接 T-01，加内部目标描述和兼容映射，补合法与非法控制（V-01、02，AC-01、02）。
- [ ] T-03 · work · 接 T-02，核发射前拒绝和 ISA 特性选择，不调用错误支持对象（V-02、05，AC-02）。
- [ ] T-04 · work · 接 T-02，补冷暖键、原件与错误副本的 A/B/A 验证（V-03、04，AC-03）。
- [ ] T-05 · work · 接 T-03、04，核原平台及原生构建结果，交 S3b 与 S4（V-01～05，AC-01～03）。
- [ ] T-06 · review · 接 T-01～05。独立复核 AC-01～04、从输入到真实消费者的证据、反控、平台排除、警告与遗漏。失败退回对应工作项，记录复审提交和 SD 结论。
- [ ] T-07 · merge · 接 T-06。按 AC-05 验冻结并集、核合入身份及下游接收，沉淀规范、修归档链接、对账材料和受保护工作树，按本仓守卫与批量台账办理。

## 9. 复审记录

2026-12-17 · stage: new · PLAN-1385 r1 · outcome: pass · next: work（T-01 可从原两目标开始）。仅完成规划核查，未连接 Spark，未执行产品测试。按[指南 §4](../guides/m35-spark-execution.md)记录后续任务和未验项。

## 10. 待澄清事项

允许增加内部描述和安全拒绝。若必须改变已发布 ABI、默认目标、旧格式或调用方选项，先列生产者与消费者影响，由后端负责人确认迁移。真正 ARM64 输出按 S3b～e 逐步交付。
