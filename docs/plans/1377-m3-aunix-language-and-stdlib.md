---
plan_id: PLAN-1377
status: drafting
feature_name: M3 W5 A09c · Aunix 三端语言与标准库复验
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-17
plan_revision: 2
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-ac, auto-a2r, stdlib]
current_step: 0
total_steps: 7
---

# [PLAN-1377] M3 W5 A09c · Aunix 三端语言与标准库复验

## 0. 变更摘要

交付平台无关的 Linux 输入和独立 x86-64 验收。使 Windows 交叉制备入口适配当前根工作区，尽早交一个可验证小包。再按 A09 采用提交在专用 Aunix x86-64 复验 AV、直接 AC、A2R 的语言与标准库。

## 1. 目标

Windows 只准备及核身份。专用原生 Aunix 仅运行已验包，保留 Linux 实际输出、主机环境、逐行适用性、资源回收和失败重放。把制备故障与语言行为分开。

## 2. 架构方案

`scripts/prepare_ace_linux.py` 读取真实作者、构建 worker、运行时和产物，写 manifest 与 plan。目标机 `scripts/ace_linux_suite.py` 的 `admit_bundle`、`admit_language_plan`、`admit_stdlib_plan` 先校验，再由 `run_language`、`run_stdlib` 及实际进程判值。1378 复用该入口。

## 3. 技术栈

原生 Windows、PowerShell 7、Zig、Rust musl 目标及所需 GNU provider、Linux ELF 链接器、原生 Aunix x86-64、Python 3.11+。 采用本仓锁定的工具链与 [固定测试组](../../scripts/test-groups.toml)。复用已注册测试和真实产物，新增夹具在 §5 标为拟增。

## 4. 需求分析与背景调查

依据 [Design 78 §11](../design/78-v06-aace-and-product-architecture.md#m3-wave5)、[A09c 主排期](../design/strategy/v06-m3-wave45.md#a09c)、[规范总览](../specs/overview.md)及[Linux 专组](../specs/auto-test-case/ace-linux-suite.md)、[1063 记录](../specs/stdlib/design/linux-validation.md)、[1269 迁移](archive/1269-ace-linux-language-legacy-stdlib.md)。规划基面 `bd3845a36f`，实测另记采用提交。

基面 `scripts/prepare_ace_linux.py` 的 ACE 指向 `experimental/ace`，C provider 也硬编码旧根。该处没有受跟踪的 Cargo.lock 和 linux_hello.at，真实文件在根 Cargo.lock 与 `crates/native/tests/cases/linux_hello.at`。`ace-linux` 已声明 workspace 为点。不能因主机遗留空目录存在而判定旧入口可用。属于静态发现，须先取实际运行证据。

**前置与分工**　T-01、02 可独立先行，独占两份制备/执行脚本的修改。T-03～05 接 1375 候选，和 1376 并行。与平台负责人错开目标机和镜像变更窗口。只在获准的目标测试账户与计划目录操作。 按[共享文件顺序](../design/strategy/v06-m3-wave45.md#writers)办理。用户已授权本轮设计与立项，分派实施后仅在 auto-lang 本案范围工作。其他仓只读核对，需改动时交责任仓。

## 5. 详细设计

### 5.1 先恢复可重建入口

1. 在干净提交查看 `git ls-files Cargo.lock crates/native/tests/cases/linux_hello.at crates/native/src/linux_text_runtime.rs crates/foreign-contract/c/parity1093_c`。查 `Preparation.run` 与 `cargo` 的默认 cwd、target、库路径、`expected_tests` 和锁摘要。分别确认 Zig、可在目标机运行的 ELF linker 与 Windows rust-lld 的身份。
2. 用 §6 小包命令记录首个真实失败。按当前受跟踪根目录修复取源、目标目录和 provider。同步核脚本引用的 Cargo package、bin、example、profile 及 release/debug 路径，确认 `auto-case` 来自当前工作区。不要建立目录链接、复制整套旧树、放宽平台准入或跳过锁校验。若其他 Agent 已修，优先复用已落主版本。
3. 在 `scripts/tests/test_fixed_groups.py` 现有 `FixedGroups` 附近补路径和错误清单的适用控制，区分可在 Windows 核的纯路径检查和 Linux 专用执行。先将修复提交在本案分支，干净复跑小包，交 1378 制备提交和命令。先保持本案在途，按共同选版流程将最新主线纳入候选。

### 5.2 组装完整清单

- 小包用 `av.parity.1078.baseline-value`、`av.parity.1085.multifile-call`。核前者 14 和后者 42，兄弟 lib.at 内容与哈希都可追溯。主包按 1375 的各模块和实际 ID 分批。`--language-cases` 与 `--language-modules` 同时给出时取交集。对所有批次做并集差和重复检查，分别检查 av、ac-direct、a2r。记录跨包、编译期诊断、宽退出、Python/FFI 平台依赖与新增 A08 样本。保留原跳过与缺声明。
- 普通语言用 `ace-linux-bundle/3`，含 23_stdlib。独立标准库用 `--stdlib-spec` 生成 /4，分开准备，分别校验。历史 1063 的 36 例、130 条是对账来源。规划时未找到可直接交给脚本的冻结 spec JSON。T-03 必须先查可复建来源，若缺则从原受跟踪测试与 1063/1269 台账按义务重建到材料目录，留可重建步骤和哈希。规范取 `crates/av/examples/ace-linux-stdlib-prep.rs` 的 SpecDoc.cases 与 SpecCase，包含 id、bucket、mode、source 原文、entry、caps、backends、expect 和必要 peer。核 `_judge_stdlib_expect` 消费的实际字段。原预期来自既有合同和独立对端，严禁从实测反填。找不回原义务时具名列缺，不能只跑两个样本就结案。
- 逐一核 1368 的 JSON/CSV 字节与 1369 的 NUL 文件、原子替换、回环 HTTP 和失败恢复，按实际适用平台补本机夹具。真实观察磁盘和对端。历史 sqlite 或其他限制保留来源，重新核当前适用性。不得以 Windows 四端结果代替 Linux。

### 5.3 目标机核验

在已授权专用机的本案隔离目录展开包，包外同父目录放每阶段全新输出。用从制备端独立记录的 revision 和 manifest SHA-256 核验，完整转移后再执行。首轮核 hello、repl、discover、tests，然后 language 与独立 stdlib。核 `result.json`、真实进程双流、信号、工具身份、终态和 `work_leftovers`。首次非零立即保留并定位，其他独立阶段换目录继续。不要在目标机现编。

对副本分别做去一格、改源摘要、错误 ELF 和改预期。前几项应在运行前拒绝。预期变异需在独立测试控制中构造内部一致的测试副本，让程序真实执行后报 FAIL，核与哈希拒绝的区别。保留原包不变。

### 5.4 通用 Linux 输入与 x86-64 目标拆分（r2）

按 [Design 83](../design/83-spark-native-linux-and-arm64.md#identity) 和 [M3.5 分工](../design/strategy/v06-m35-delivery-roadmap.md#writers) 办理。第一份交付为可在另一树复建的 Linux 输入清单。按 1375 的源和检查身份保留 Auto 输入、兄弟模块、原始预期、平台能力、provider 及标准库独立判据，注明每条可移植范围，交 1381、1383、1384。第二份才是本案签收的 Windows 制备 → x86-64 Aunix 实跑。原 /3、/4、hello、repl、tests 及平台专属负控全部保留。不要把 check_platform 放宽到 ARM。Spark 原生按新入口验收，旧脚本归本案。S4d 接手新增 Spark → x86-64 的制备，与本案基线在 Aunix 对照，差异通过前不替换 Windows 路径。

**合入交接**　交 1378 可重制入口，交 1376、D06、J01 同版各端覆盖差异、未验清单和目标证据。核材料目录、远端暂存与专树各自清理情况。 同步[总表](../design/strategy/v06-m3-delivery-roadmap.md#wave-5)与[本案排期](../design/strategy/v06-m3-wave45.md#a09c)的状态、提交和归档链接。

### 规范增量

下表为拟沉淀项。独立复审核实后按实填前置元数据。若仅补证据而无合同变化，记录对应原因，不扩展后端承诺。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/ace-linux-suite.md` | 旧工作区路径调整为已验证的当前制备入口及版本绑定 | 支持可重建交叉制备 | AC-01 |
| SD-02 | modify | `docs/specs/stdlib/design/linux-validation.md` | 在历史收据后增加 W5 的同版适用性与剩余项 | 区分语言和标准库核算 | AC-02、AC-03 |

## 6. 测试设计

**全部待执行。** V-01～06 由 work 执行，review 独立复核，merge 核冻结输入与适用并集。§5 的完整路径及精确值是相应检查的一部分。

| ID | 输入与实际入口 | 应观察的结果和反控 | 验收 |
|---|---|---|---|
| V-01 | 根路径与 /3 小包制备，Aunix 两个 Case | 锁与提交真实，三端分别得到 14、42，缺路径和错误版本无法通过 | AC-01 |
| V-02 | 目标机 hello、repl、discover、tests | Hello 双流及 AV guest 核对，REPL 真实执行，实际发现与清单逐名一致 | AC-01 |
| V-03 | 1375 完整投影，逐模块 language | 按平台逐键守恒，成功、预期诊断、原跳过和未声明分列 | AC-02 |
| V-04 | /4 标准库与文件、回环、错误恢复 | 按原字节和对端判定，真实失败保旧与回收，54 条迁移去向可追 | AC-02 |
| V-05 | 缺格、坏摘要、错误格式和改 oracle | 准入错误 exit 2，真实预期错 exit 1，正本重放绿，收尾无未解释残留 | AC-03 |
| V-06 | 通用两例投影到 x86，另在控制副本给出架构不符的 ELF 或 ARM 宿主身份 | 源与预期不变。原 x86 专组应在运行前拒绝错件，ARM 未就绪不影响原正控 | AC-06 |

### 操作顺序

在本案专树按[执行指南](../guides/m3-wave45-execution.md)第 1 节设置 `$plan = 1377` 和独立新轮次 `$P`。在 Windows 另设本次会话变量 `$zig`、`$elfLinker` 为已核实的绝对路径，先看小包。制备失败查同级 preparation 目录的 commands.json。

```powershell
git status --short
git rev-parse HEAD
git ls-files Cargo.lock crates/native/tests/cases/linux_hello.at crates/native/src/linux_text_runtime.rs crates/foreign-contract/c/parity1093_c
python -B scripts/fixed-tests.py ace-linux --select-only
if ($LASTEXITCODE) { throw 'Linux group missing' }
python -B scripts/prepare_ace_linux.py --out "$P/pilot" --zig $zig --elf-linker $elfLinker --language-cases av.parity.1078.baseline-value av.parity.1085.multifile-call
if ($LASTEXITCODE) { throw 'inspect pilot-preparation/commands.json' }
Get-FileHash -Algorithm SHA256 "$P/pilot/manifest.json"
```

完整轮次取 T-03 交付的 `$modules` 非空数组和 `$spec` 绝对路径。每批更换目录名并留存 manifest 的独立摘要。制备使用干净候选，不传 `--allow-dirty`。

```powershell
if (!$modules -or !(Test-Path -LiteralPath $spec -PathType Leaf)) { throw 'missing frozen inputs' }
python -B scripts/prepare_ace_linux.py --out "$P/lang-01" --zig $zig --elf-linker $elfLinker --language-modules @modules
if ($LASTEXITCODE) { throw 'language bundle failed' }
python -B scripts/prepare_ace_linux.py --out "$P/stdlib" --zig $zig --elf-linker $elfLinker --stdlib-spec $spec
if ($LASTEXITCODE) { throw 'stdlib bundle failed' }
Get-FileHash -Algorithm SHA256 "$P/lang-01/manifest.json","$P/stdlib/manifest.json"
```

只在原生 Aunix 执行下段。预设 `SCOPE` 为该案远端绝对目录、`REV` 为候选完整提交、`LANG_SHA` 和 `STD_SHA` 为各自 Windows 端给出的十六进制小写摘要。小样轮将下方 lang-01 换成 pilot，使用 pilot 的独立摘要，先只执行到第一个 done。正式轮再用 lang-01 和 stdlib。每批结果使用独立目录。

```bash
set -eu
b="$SCOPE/lang-01"
for stage in hello repl discover tests language
do
  python3 "$b/ace_linux_suite.py" --bundle "$b" --revision "$REV" --manifest-sha256 "$LANG_SHA" --out "$SCOPE/lang-01-$stage" --stage "$stage"
done
b="$SCOPE/stdlib"
python3 "$b/ace_linux_suite.py" --bundle "$b" --revision "$REV" --manifest-sha256 "$STD_SHA" --out "$SCOPE/stdlib-result" --stage stdlib
```

修改固定组入口时核 `infra-fixed` 的适用控制，Linux 专项仅在专用环境。选中行数为零、缺工具、平台错误、源不一致或遗漏目标阶段均不能签收。准备、传输、发现、实跑与清理分列。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、02 从当前树可重建并在专用环境实际启动。 |
| AC-02 | work | V-03、04 适用承诺按端逐项满足，未执行有正当边界，不能缩减义务。 |
| AC-03 | work | V-05 负控能区分准入与语义错误，结果和清理可核。 |
| AC-04 | review | 复核目标机身份、真实 ELF/worker 与依赖，抽验一个多文件和一个标准库结果。 |
| AC-05 | merge | 候选工具落主，证据与 1376 一致，所有必做项满足，桌面由 1378 单列。 |
| AC-06 | work | 通用输入清单可复建，x86 目标独立验收，未用 Spark 的结果关闭 Aunix 义务。 |

## 8. 执行步骤

预定 `plan-1377-dev`，按仓内分组布局使用 `D:/autostack/.wt/lang-1377/auto-lang` 或宿主已关联的本案专树，已有树不重复创建。主检出更新本文件。登记 `D:/autostack/plan-artifacts/plan-1377/`，任务系统如有则沿用下列 ID。

- [ ] T-01 · work · 核当前路径，冻结旧入口首败和工具，列 1063/1269 可重建输入，先交 1381、1383、1384 两个通用样本与独立预期（V-01、06，AC-01、06）。
- [ ] T-02 · work · 接 T-01，修制备路径并做路径控制，小包在专机验，交 1378 和选版负责人（V-01、02，AC-01）。
- [ ] T-03 · work · 接 T-02、1375 清单，重建标准库 spec 与语言各批投影，预核无遗漏（V-03、04，AC-02）。
- [ ] T-04 · work · 接 T-03，冻结并传输，执行目标各阶段与副本负控，核对进程收尾（V-02～05，AC-01～03）。
- [ ] T-05 · work · 接 T-04，逐端对账、回流并复验，交同版结果和材料去向（V-03～05，AC-02、03）。另按 §5.4 核通用样本最终增量与 1378 接收的 x86 制备及 Aunix 记录（V-06，AC-06）。
- [ ] T-06 · review · 接 T-01～05。独立核原始输入、实际路径、反例与每项 AC，按 §7 的 AC-04 专查易误判处，独立核 AC-06 平台归属。记录遗漏、未解项、格式和告警、SD 范围及复审提交。有缺口退回对应任务。
- [ ] T-07 · merge · 接 T-06。按 AC-05 验冻结并集与交接，核主线采用身份、规范、归档和链接，按 AGENTS 处理材料、登记、守卫扫描与专树。按批量台账核是否到期，单实例错开其他 Agent。

## 9. 复审记录

2026-12-17 · stage: new · PLAN-1377 r1 · outcome: pass · next: work（T-01 可先做制备核查，目标机验证须有独立窗口）。仅完成规划核查，未建实施树，V 项、独立复审和合并均未执行。执行时按 [§4 交接格式](../guides/m3-wave45-execution.md)记录各轮实测、首败和未验项。

2026-12-17 · stage: new · PLAN-1377 r2 · outcome: pass · next: work（先恢复 x86 路径，同时提取可重建的通用输入）。用户批准 M3.5 并行。基于 b18d7d97e5 增补 §5.4、V-06、AC-06 与 T-01/05/06，保留 r1 原验收与任务数。原未执行，未复用结果。

2026-12-18 · stage: handoff · from PLAN-1374 r2（交付 `546491ea83` / 合入 `8e550884fe`，正式复审 final pass）· outcome: received. S4c 可复用平台无关次序与受控源：`crates/abi/tests/cases/ffi_3b_slice_async_parity_1310.rs` V03/V06 给出 A 受理/取消、cancel flag 在 port Released 后保活、B 登记后 A 迟到 999 只 drop、B 44、复用 generation 隔离、15ms timeout `-2147483641`、`abort_submit`、重复完成和完成优先于 cancel 的可重建序列；AC 直接端 256 槽/PE/返回码与 Win64 event/SRW API 是 Windows 特定实现，POSIX 等待、Linux ABI 与实际加载由 S4a～c 实施。Windows receipt 与 Linux/AArch64 误标负控见 [正式复审](../reviews/plan-1374.md) 与 [归档计划](archive/1374-m3-async-ffi-terminal-states.md)；Win64 结果不得复制为 Linux 结果。L-06 保留：直接 AC 生成路径固定 `timeout_ms=-1`，A2R/A2C 无语言取消/超时/select；分端表见 [FFI 能力表 §5.3](../specs/auto-abi/ffi-capability-gap-audit.md#53-plan-1374-分端异步终态实测表win64-x64)。

## 10. 待澄清事项

目标机、交付目录与工具来源由平台负责人确认。缺窗口时先做可独立的制备和输入核对，保留目标阶段待验。历史缺原始预期或要新增平台能力时请对应标准库负责人裁定。
