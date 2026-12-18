---
plan_id: PLAN-1372
status: archived
feature_name: M3 W4 A08c · 跨帧错误、写回与清理
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-18
plan_revision: 1
supersedes_spec_components: []
new_spec_components:
  - SD-01@docs/specs/auto-av/language-parity.md
  - SD-02@docs/specs/auto-test-case/language-feature-matrix.md
  - SD-03@docs/specs/auto-mir/owned-access-profile.md
  - SD-04@docs/specs/auto-mir/record-method-lowering.md
  - SD-05@docs/specs/ace-migration/m2-denominator.md
  - SD-06@docs/specs/auto-ac/language-native-lane.md
touched_goals:
  - M3-W4-A08c
  - D-1145-05
  - D-1163-02
  - D-1372-01
affects: [auto-av, auto-ac, auto-a2r, auto-test-case]
current_step: 7
total_steps: 7
---

# [PLAN-1372] M3 W4 A08c · 跨帧错误、写回与清理

## 0. 变更摘要

复现双层 finally 改写可变参数和动态脚本 catch 两个历史差异。核正常返回、跨帧传播、重抛、未捕获与非语言失败。

## 1. 目标

按语言既有可变参数合同保留已生效的写入。失败调用没有可读返回值。原始诊断来源可追踪，释放次序、退出后的状态与下一次调用均正确。

## 2. 架构方案

比较受检源码生成的 Invoke、Raise 和错误分支。进入 `crates/av-core/src/av.rs` 的 `unwind_to_invoke`，追踪被弹出的帧、`release_frame_owned_lifo`、`owned_kill_slot` 与 `write_language_error`。与正常返回的参数写回及 AC、A2R 同源消费者比较。先验证帧中实际变化，避免在 catch 处合成结果。

## 3. 技术栈

Rust、AV 帧与诊断追踪、原生 MIR、A2R 生成 Rust、普通 .at 和脚本 .as。 采用本仓锁定的工具链与 [固定测试组](../../scripts/test-groups.toml)。复用已注册测试和真实产物，新增夹具在 §5 标为拟增。

## 4. 需求分析与背景调查

依据 [Design 78 §10](../../design/78-v06-aace-and-product-architecture.md#m3-wave4)、[A08c 主排期](../../design/strategy/v06-m3-wave45.md#a08c)、[规范总览](../../specs/overview.md)及[原生异常协议](../../specs/auto-ac/native-scheduler-and-unwind.md)、[1145 原始复现](1145-ace-a2r-language-corpus-parity.md)、[1226 复验](1226-ace-av-and-fixed-gate-closure.md)。规划基面 `bd3845a36f`，实测另记采用提交。

13_errors 的 24 例已声明 AV、直接 AC、A2R。D-1145-05 的最小源当前保存在 `crates/a2x-worker/tests/cases/lang_a2r_1115.rs::v1145_cross_call_finally_cleanup`。其历史 AV 得 0，A2R 得 42。公共组未覆盖这个额外样本。D-1163-02 的脚本行在 10_dynamic。

**前置与分工**　T-01 可立即做。主写 `crates/av/tests/cases/plan1087_errors.rs` 和 10、13。改 av.rs 前接 1370 的实际修改，涉及生成器降层先接 1371。无交叉可并行。 按[共享文件顺序](../../design/strategy/v06-m3-wave45.md#writers)办理。用户已授权本轮设计与立项，分派实施后仅在 auto-lang 本案范围工作。其他仓只读核对，需改动时交责任仓。

## 5. 详细设计

### 5.1 精确复现与归因

1. 从 `v1145_cross_call_finally_cleanup` 逐字取源，保留 `inner(t.mut)`、`middle(t.mut)`、`fail("deep-boom")` 与两层 finally。外层以 Trace(0) 进入。inner 将 n 改为 n×10+1，middle 改为 n×10+2，外层 catch 应读 12 并返回 42。A2R 必须经过 rustc 且实际输出 `value:42`。确认测试没有因缺工具提前返回。
2. 在 `plan1087_errors.rs` 用 `lower`、`load` 及原执行辅助函数跑同源，记录到达的 handler、n、原错误位置、调用帧与分配释放。增加可辨别错误次序的近邻，将内层 1 改为 3，预期 32。另作正常返回、仅内层写入和 catch 后第二次调用，防止重复写回、只处理最外层或按字面量特判。
3. 若 n 为 0、1、2、21，按内层写、离帧、外层 finally、外层离帧、catch 顺序记录首个偏离。核参数映射、别名、临时值及销毁先后，先比较正常返回再确定修复位置。不得把失败调用的 result slot 当作成功结果写回，也不能把所有 locals 无差别发布。
4. 先保留 A2R 原专测。在受支持端通过后，拟将跨帧样本增加到 `crates/auto-lang/test/cases/language/13_errors/catch-finally.case.ad`，独立列值和诊断。直接 AC 先核真实支持。若有合同争议按 §10 处理。

### 5.2 另外两种错误不可混用

脚本 `10_dynamic/objects-null.case.ad` 中 `av.parity.1084.boxed-nil-arithmetic-script-catch` 保留虚拟 `errors.as`。缺值为 null，计算加一触发错误，只有命中原文 `TypeError: unsupported operand type(s) for +: 'NoneType' and 'int'` 才返回 42。对照修改 catch 比较文本应得到 0。AC 如退出 70 查 trap、装箱和分发，不能修改预期接受 70。

`13_errors/uncaught.case.ad` 对照捕获与未捕获。按端保留原 message、诊断码和阶段。直接 AC 的未捕获错误须同时有认证尾行和对应退出。普通业务 return 73 或孤立 stderr 不能冒充。错误起点用 `rethrow_keeps_original_index_error_span` 核实。

**合入交接**　向 1374 交宿主失败边界，向 1375 交双层写回与脚本逐端结论。只更新 D-1163-02 的脚本行，合并时核 1371 的另三行。 同步[总表](../../design/strategy/v06-m3-delivery-roadmap.md#wave-4)与[本案排期](../../design/strategy/v06-m3-wave45.md#a08c)的状态、提交和归档链接。

### 规范增量

下表为拟沉淀项。独立复审核实后按实填前置元数据。若仅补证据而无合同变化，记录对应原因，不扩展后端承诺。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-av/language-parity.md` | 补已验证的错误路径写回、来源与帧终态 | 区分成功返回值和已生效的写入 | AC-01、AC-02 |
| SD-02 | modify | `docs/specs/auto-test-case/language-feature-matrix.md` | 修订 LFM-12 与脚本差异逐端状态 | 防止专测遗漏 | AC-03 |
| SD-03 | modify | `docs/specs/auto-mir/owned-access-profile.md` | `wb_p<param-index>` 字段身份与错误展开的调用者槽写回规则 | 共享调用/结果包装的合同需要与实际槽位、错误出口一致 | AC-01、AC-03 |
| SD-04 | modify | `docs/specs/auto-mir/record-method-lowering.md` | record `.mut` 实参直接使用调用者槽，正常/错误路径写回各守其口 | 防止 lowering 再制造不可达的私有借用临时 | AC-01、AC-03 |
| SD-05 | modify | `docs/specs/ace-migration/m2-denominator.md` | 历史 D-1163-02 的 OPEN 注记补 2026-12-18 已逐行关闭事实 | 清理旧规范与当前台账矛盾 | AC-03 |
| SD-06 | modify | `docs/specs/auto-ac/language-native-lane.md` | 把 D-1163-02 从当前缺口/边界列表注记为已关闭 | 清理相邻规范 OPEN 残留 | AC-03 |

## 6. 测试设计

**全部待执行。** V-01～05 由 work 执行，review 独立复核，merge 核冻结输入与适用并集。§5 的完整路径及精确值是相应检查的一部分。

| ID | 输入与实际入口 | 应观察的结果和反控 | 验收 |
|---|---|---|---|
| V-01 | 原始 Trace(0) 输入与改数对照 | 12、32 分别命中，原程序 42，保留 deep-boom 来源 | AC-01 |
| V-02 | 正常返回、第二次调用、释放检查 | 失败返回槽不可读，frames_remaining=0，分配与释放身份相同且 arena.live()=0 | AC-01 |
| V-03 | 1084 原脚本、错误文本改一字符 | 原值 42，变异 0，核 PE 原始退出及诊断 | AC-03 |
| V-04 | 1096.uncaught-not-success、重抛和普通 return 73 | 保留 final-parity-uncaught 与原 span。单一退出码不成立 | AC-02 |
| V-05 | 预算、取消、无权限和主机 I/O 故障 | 沿原测试终态，handled_language_errors 不误增，清理完整，后继可执行 | AC-02 |

### 操作顺序

在本案专树按[执行指南](../../guides/m3-wave45-execution.md)第 1 节设置 `$plan = 1372` 和独立新轮次 `$P`。先在同一 PowerShell 会话载入[单例函数](../../guides/m3-wave45-execution.md#probe)。

```powershell
cargo t ace-av --prepare-only
if ($LASTEXITCODE) { throw 'prepare focused group' }
cargo t ace-av --test-name unwind_releases_three_activations_and_allows_a_second_call --out "$P/focus-1"
if ($LASTEXITCODE) { throw 'inspect focus-1' }
cargo t ace-av --test-name console_authority_cancellation_and_io_failure_stay_outside_catch --out "$P/focus-2"
if ($LASTEXITCODE) { throw 'inspect focus-2' }
$groups = @('case-av-language-parity','case-ac-language-parity','case-a2r-language-parity')
cargo t @groups --prepare-only --out "$P/prepare"
if ($LASTEXITCODE) { throw 'inspect preparation' }
Invoke-M3LanguageProbe 'av.parity.1084.boxed-nil-arithmetic-script-catch' ac
```

另在 `ace-a2x` 独立准备后运行 `v1145_cross_call_finally_cleanup`，核实际编译产物。AV 侧补 `verifier_rejects_reading_the_failed_call_result`。完整职责以 `ace-av` 及受影响的 `ace-native`、`ace-a2x` 为主。改共享调用或异常降层须补 `ace-source`、`ace-lowering`、`case-a2py-language-parity` 和 965 集成组。

按[指南 §3](../../guides/m3-wave45-execution.md#gates)执行同一 `$groups` 的 `--run-prepared`。改过输入或切换提交必须使用新的准备轮次。定向命中、完整组、首次失败、重放、未执行与排除分开核算。Windows 不执行 Linux 或 WSL 腿。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、02 写回顺序、失败槽、释放与恢复全部有断言。 |
| AC-02 | work | V-04、05 区分真实语言异常、业务退出与非语言取消。 |
| AC-03 | work | V-03 脚本按原源复验，公共作者与两笔台账按证据更新。 |
| AC-04 | review | 独立重放改数近邻及重抛，核写回先于必要的资源释放，确认未伪造诊断。 |
| AC-05 | merge | 冻结并集和新旧作者对比有效，1374、1375 收到结论。 |

## 8. 执行步骤

预定 `plan-1372-dev`，按仓内分组布局使用 `D:/autostack/.wt/lang-1372/auto-lang` 或宿主已关联的本案专树，已有树不重复创建。主检出更新本文件。登记 `D:/autostack/plan-artifacts/plan-1372/`，任务系统如有则沿用下列 ID。

- [x] T-01 · work · 从 1145 的现有 A2R 源复现双端，定位差异，再跑原脚本（V-01、03，AC-01、03）。[✅ 2026-12-18：基线 `plan1087_errors` 14 选中/执行，9 PASS、5 FAIL，五红均为 `Success { value: I32(0) }`；原 A2R 专测 `v1145_cross_call_finally_cleanup` PASS（0.499s，实产 exe 直接 stdout `value:42` exit0）；1084 原始直接 AC `mn-probe-receipt` 原始 PE exit42。]
- [x] T-02 · work · 接 T-01，在 plan1087_errors.rs 补 32、正常返回与失败重试近邻，沿 unwind_to_invoke 核写回（V-01、02，AC-01）。[✅ 2026-12-18：新增 6 个 AV 专测（1145 原源、内层 1→3 得 32、正常返回 12、仅内层写入、catch 后二次调用 1→11、两帧局部释放），并扩两项既有恢复断言；修复后同模块 14/14 PASS（新测 0.072–0.095s），AV 定向旧例 `av_method_modes` 15/15、`av_owned_r1_replay` 12/12、`plan1338_memory_safety` 7/7 PASS。]
- [x] T-03 · work · 接 T-02，修复已定位根因，补未捕获、重抛和宿主分类，交 1374（V-04、05，AC-02）。[✅ 2026-12-18：首轮修复 lowering 同槽与 `wb_p<param-index>` 后，复审 F-01 要求写回先于帧释放；修复提交 `2cdd1b5c8c` 把 `unwind_to_invoke` 改为取出 mut 终值 → `commit_slot_write` 到调用者实参槽 → `release_frame_owned_lifo`/frame leave，commit 资源/故障拒绝时仍先清完已弹出帧及未提交的 write-back 再终止（不进入 catch）。新增 `owned_mut_writeback_commits_before_the_remaining_frame_sweep`（lifecycle `Own Received` 必须在 `Swept` 与 `FrameLeave` 之前）和 `owned_mut_writeback_commit_fault_finishes_unwound_frame_cleanup`（遍历 fault 点命中 write-back 拒绝，Infra、handled=0、frames_remaining=0、alloc/free 身份相同且 arena.live()=0）；聚焦 16/16 PASS（最终组中新两测 0.092658/0.086573 s）。V-04 未捕获文本/span、`return 73` 成功断言、原重抛 span、frame-budget/console-IO/取消及恢复均保持 PASS。]
- [x] T-04 · work · 接 T-01，独立核脚本、直接 AC 和合法对照，按实际支持补作者行（V-03，AC-03）。[✅ 2026-12-18：1084 原始脚本直接 AC 原始 PE exit42（`mir-lowering=7`、MN-COLL live=0 allocs=12 frees=12 invalid=0）；一字符 `'NoneType'`→`'Nonetype'` 变异后直接 AC exit0、AV/A2PY/A2R 同源对照亦为 0；共享作者新增 `av.parity.1372.cross-call-finally-cleanup`（四端）；复审 F-02 后已把矩阵头部更新为 AV/AC/A2R/A2PY = 753/636/670/668 RUN（A2PY 另 2 既有 SKIP）并清掉 D-1163-02/D-1145-05 的 OPEN 残留（含 m2-denominator、language-native-lane 的时点注记）；F-04 已新增具名 `D-1372-01` 包装器债务。]
- [x] T-05 · work · 接 T-03、04，核 24 例增量、专测、释放及组结果，交差异表（V-01～05，AC-01～03）。[✅ 2026-12-18：修复后冻结提交 `2cdd1b5c8c` 的 `final-03` 准备 10 组（327.773 s，prepared sha `57d77429…`）；`run-main10-r3` **gate_passed=true，8175 executed 全 PASS**（ace-av 2623、ace-native 540、ace-a2x 713、ace-lowering 12、ace-source 1431、ace-adapters 129、四端 753/636/670/668；23 既有 ignored，0 nextest not_run；driver 724.086 s），`run-965` **15/15 PASS**（gate true，driver 2.543 s）。首轮/r2 的 HTTP、UDP、A2PY 打印序 flaky 均隔离重放 PASS，首败与重放分开保留；详细见 §9。]
- [x] T-06 · review · 接 T-01～05。独立核原始输入、实际路径、反例与每项 AC，按 §7 的 AC-04 专查易误判处。记录遗漏、未解项、格式和告警、SD 范围及复审提交。有缺口退回对应任务。[✅ 2026-12-18：独立 `review-1372` final-scope 三轮：首轮 needs_fix F-01..F-04、第二轮 needs_fix F-05/F-06、第三轮 final pass；无新 finding。reviewed_commit `a2e82507f4cf0b672f95282fdfa917ecaeb601b7`，正式复审 [plan-1372.md](../../reviews/plan-1372.md)（docs-only commit `24eb8597af2be3d53d4451a1157db6852d24b034`）；AC-01..AC-04、SD-01..SD-06 PASS，AC-05 留 T-07/merge。]
- [x] T-07 · merge · 接 T-06。按 AC-05 验冻结并集与交接，核主线采用身份、规范、归档和链接，按 AGENTS 处理材料、登记、守卫扫描与专树。按批量台账核是否到期，单实例错开其他 Agent。[✅ 2026-12-18：reviewed `a2e82507f4`（复审 commit `24eb8597af`）先 rebase 到 `a5ddc38872`，五提交映射 `d61b401d34/09a8f70dfe/4ba46f04c4/72cb95aa0b/5c3f0d1b2f`，仅保留 master 的归档链接并合并矩阵上下文；`git merge --ff-only plan-1372-dev` 使 master `a5ddc38872→5c3f0d1b2f`。同树 `merge-01` 并集 10 组 `gate_passed=true`、**8176 executed 全 PASS**（ace-av 2624 含主线上 1374 的 1 个 full 测试），965 单列 **15/15 PASS**；本报告的清理与材料折叠见下。]

## 9. 复审记录

2026-12-17 · stage: new · PLAN-1372 r1 · outcome: pass · next: work（T-01 从 1145 源开始）。仅完成规划核查，未建实施树，V 项、独立复审和合并均未执行。执行时按 [§4 交接格式](../../guides/m3-wave45-execution.md)记录各轮实测、首败和未验项。

2026-12-18 · stage: work · PLAN-1372 r1 · outcome: work-owned AC-01..AC-03 pass · next: review（T-06） · worktree `D:/autostack/.wt/lang-1372/auto-lang` / branch `plan-1372-dev` / 基面 `0fafa525ee399f5519b3c0f447ba6ab0284ce86c` / 并入 master `e361073e5a`（merge `9dd7af3c0f`）/ HEAD `c77f909ff3`（实现 `a2c272919b`、规范与台账 `c77f909ff3`）；clean 提交，prepared source_state=`b6f48d7abc5a3ada8d5adb765791c591ff6f9afe4177ab2658f55a1f9a2c653a`。T-01..T-05 已勾选；唯一 scratch `D:/autostack/plan-artifacts/plan-1372/auto-lang/`。

**已实施**：`crates/lowering/src/hir_adapter.rs` 让 record `.mut` 实参直接使用调用者实际槽（owned 仍 move-in、data 仍 Copy），result wrapper 的写回字段从序数名改为参数位 `wb_p<param-index>`，ForeignCall 的写回跳过 `temp == target` 的自写；`crates/av-core/src/av.rs` 的 `Frame` 保存 `mut_writebacks`（wrapper 字段位 → 调用者实际槽），`unwind_to_invoke` 在释放被退出帧前先取出各 `mut` 参数终值、保留 owned 生命周期并 `commit_slot_write` 回调用者实参槽，再清理其余局部并传播原语言错误；不读取失败 `f0`。`MIR_LOWERING_VERSION` 6→7、`AUTO_LANGUAGE_MIR_LOWERING_VERSION` 10→11，并同步 `auto-test-cases` 三处镜像。`plan1087_errors.rs` 增 6 个 AV 专测（1145 原源、内层 1→3 得 32、正常返回 12、仅内层写入 / 中间无 handler、catch 后二次调用 1→11、两帧局部 Str 释放），扩 2 个既有测试（预算失败后正常复用；I/O/取消失败后健康 console 复用）；共享作者新增 `av.parity.1372.cross-call-finally-cleanup`（四端）。SD-01..04 规范、LFM-12 以及 LFM-07/LFM-11、D-1145-05 CLOSED、D-1163-02 CLOSED（1084 行）已提交。

**首败/基线**：冷准备 `ace-av` 1853.345 s（其中 preparation 1848.860 s）。`before-01/baseline-module/results.json`：command exit1、driver 10.128 s、14 selected/executed、9 PASS / 5 FAIL；五红均为 `Success { value: I32(0) }`，即错误被 catch 但 `t.n` 未写回（D-1145-05 原症状）。未写回的五例为 1145 原源、内层 1→3、两帧局部释放、跨无 handler 中间帧、catch 后第二次调用；normal-return、uncaught、return73、rethrow、verifier、frame-budget、console-authority 基线通过。**修复后定向** `before-01/fix-02-module`：同模块 14/14 PASS（driver 6.654 s，command 7.453 s，0 excluded/not_run）；新增六测 exec_time 0.074478、0.086822、0.072268、0.094857、0.084065、0.094316 s（0.072–0.095 s）。相邻定向：`av_method_modes` 15/15、`av_owned_r1_replay` 12/12、`plan1338_memory_safety` 7/7（driver 6.480/6.412/7.758 s）均 PASS。`ace-a2x` 原专测 `v1145_cross_call_finally_cleanup` 1/1 PASS（0.499 s；driver 13.193 s），实产 `target/a2x-out/lang-1115/v1145-cross-call-finally/a2x_lang_case.exe` 直接运行 stdout `value:42`、exit0。

**V-03/V-04 对照**：共享作者 lint exit0（47 case files、821 cases）。`identity-inventory` 为 47 文件 / 821 唯一 Case / 3104 检查行；`13_errors` 中 catch-finally 24 例（原 23+新 1）+ uncaught 1=25 例，AV、直接 AC、A2PY、A2R 各 25 RUN；新例四端源 oracle 身份一致（source SHA-256 `d92336ea…`）。1084 原脚本直接 AC 原始 PE `exit_code=42`（`mir-lowering=7`；MN-COLL live=0 allocs=12 frees=12 invalid=0；stderr 无 `MN-LANG-ERROR`）；仅把 catch 比较的 `'NoneType'` 改为 `'Nonetype'` 的同源变异得直接 AC 原始 exit0，AV exit0、A2PY `value:0`、A2R `value:0` 四端均 PASS。新例 `av.parity.1372.cross-call-finally-cleanup` 在 AV、直接 AC、A2PY、A2R 的最终组中分别 PASS/42→value42→value42（见下）；uncaught 保留 `final-parity-uncaught` 原文与 span、普通 `return 73` 是成功而不是语言错误。

**最终冻结并集（`final-02`，clean `c77f909ff3`）**：一次 `cargo t @groups --prepare-only --out final-02/prepare`（11 组，exit0，command 1222.855 s，preparation 1222.513 s；prepared sha256 `7d407e0039c4036bc5cc4460ddbc6b446c097149aea5698300b7061aed9ce93d`）。首次 final-01 准备在外层 fixed-tests 为 46.235 s、exit2；其 child `cargo nextest archive` 记 45.735 s、exit101，rustc 进程 `0xc000001d` `STATUS_ILLEGAL_INSTRUCTION`（无代码诊断；保留 `final-01/prepare/0/archive-0.command.json` 与 `final-01/logs/prepare.log`），同源码换 `final-02` 成功。`final-02/run-main10`（`prepared-main10.json`，sha256 `7dfadd90…`）command exit0、driver 736.399 s、command 738.533 s、`gate_passed=true`、prepared/source state 同为 `b6f48d7a…`：`ace-av` **2621 PASS**（excluded 1 ignored）、`ace-native` 540 PASS、`ace-a2x` 713 PASS（excluded 15 ignored）、`ace-lowering` 12、`ace-source` 1431 PASS（excluded 1 ignored）、`ace-adapters` 129 PASS（excluded 6 ignored）、`case-av-language-parity` 753 PASS、`case-ac-language-parity` 636 PASS、`case-a2r-language-parity` 670 PASS、`case-a2py-language-parity` 668 PASS；10 组合计 **8173 executed、0 FAIL/ERROR、0 nextest not_run、23 既有 ignored excluded**。四个 case 报告各保留 3104 inventory rows；未选行是 NOT_RUN，既有 AV/AC/A2R 348 SKIP 与 A2PY 2 SKIP 未动。`case-ace-m2-control-effects-965` 单独收尾 **15/15 PASS**、`gate_passed=true`、driver 2.649 s、command 3.221 s（`final-02/run-965/results.json`）；该组 `tools=[]` 的 suite 条目在统一 `--run-prepared` 审计缺 `AUTO_FIXED_CASE_PARENT`：首次 `final-02/run` 1.056 s exit2，去掉 965 条目后的 `run-main` 仍因 `--run-prepared` 重放整份 manifest 报同一错误（0 测试执行）；未改源/脚本，仅从已验 `prepared.json` 派生单条目 `prepared-965.json`（sha256 `f0876540…`）并把它与同源 `case-av-language-parity` 的相同 `case-parent/av/av-providers` 绑定合并后实跑。原始 965 条目/失败日志均保留；这属于既有 fixed-tests suite-group 包装边界，最终结果按各命令如实分列。

**最终组内新测与交接**：修复前 c77 `final-02` 的 `ace-av` `plan1087_errors` 八测 exec_time 为 0.085063/0.087332/0.091549/0.092711/0.097750/0.099075/0.099183/0.106475 s（均 <0.11 s）；四端新例均 PASS（AC 42、A2R/A2PY `value:42`）。全量 `ace-av` 中既有 `publish_1147::pub_1147_race_helper` 1 ignored、`ace-a2x` 15 个既有 ignored、`ace-source` 1 ignored、`ace-adapters` 6 ignored 原样保留。给 1374/1375：见前述 `D-1145-05` 根因/修复与边界（语言错误、资源/预算/取消不混入 catch）；1084 脚本行与两条债务已实证，整笔 D-1163-02 关闭；`scripts/spec-lint.py` 仅有 4 个既有缺 project.md 错误与 483 warnings（无 1372 文件错误）；`git -c core.whitespace=cr-at-eol diff --check` 0。规范增量 SD-01..04 已在 `c77f909ff3`；T-06 独立复审与 T-07 merge/落地/归档/清理仍 pending，未宣称最终合并门。

2026-12-18 · stage: review（final） · PLAN-1372 r1 · reviewer_identity: `review-1372` 独立子代理 · reviewed_commit: `c77f909ff378f0fa1b1d5bd09535d659278ce596` · outcome: **needs_fix** · next: work（T-03/T-04/T-05 reopen） · worktree 未改、未写 review commit。AC-01 行为过但顺序条款落 F-01；AC-02 PASS；AC-03 未完全满足；AC-04 FAIL；AC-05 留 merge。

**F-01 High（AC-04 / SD-01/03/04）**：c77 实际顺序为「取出 mut 终值 → release_frame_owned_lifo → commit 到调用者槽」，不满足 AC-04「写回先于必要的资源释放」；新释放测试只比 alloc/free 集合，未断言 event 顺序，三个 SD 与 §9 描述均与旧代码相反。**F-02 Medium（AC-03 / SD-02）**：language-feature-matrix 头部仍为 AV 752 / AC 635 / A2R 669 / A2PY 667+2S（应 753 / 636 / 670 / 668+2S），L127 仍称 D-1163-02 `1 OPEN`、L129 仍把 D-1145-05 当开放缺陷，m2-denominator L465 仍称 OPEN。**F-03 Low（证据簿记）**：§9 把 fix-02 六测与 final-02 八测时间混合（fix-02 应为 0.074478/0.086822/0.072268/0.094857/0.084065/0.094316 s；final-02 八测应含 0.106475 而非 0.086822）；T-05 写「新增 6 个」实际共新增 8 个、扩展 2 个；final-01 首败的外层 fixed-tests 46.235 s/exit2 与 child cargo-nextest 45.735 s/exit101 未分层。**F-04 Low（包装器）**：965 `tools=[]` suite 条目的 case-parent 绑定缺口为既有 fixed-tests/test-groups 边界；派生 manifest 结果真实但不应称官方一次回放，应具名披露并记 debt。 reviewer 独立重放保留 AV debug 测试二进制 `plan1087_errors`：14 passed/0 failed、exit0（0.1368 s）；未改任何输入/证据。

2026-12-18 · stage: work repair（F-01..F-04 后） · PLAN-1372 r1 · outcome: work-owned AC-01..AC-03 pass（待再复审） · next: review · worktree `D:/autostack/.wt/lang-1372/auto-lang` / branch `plan-1372-dev` / HEAD `2cdd1b5c8c`（parent `c77f909ff3`；clean） / prepared source_state=`db63f2e6ff7cfcef304af904b293c072c48206133b5974a0790e56bda679eb4a`。F-03 的时间/新增数/首败层级、F-02 的计数与 OPEN 残留已改；F-04 增 `D-1372-01`。`git -c core.whitespace=cr-at-eol diff --check` 0；`plan1087_errors.rs` rustfmt PASS；2cdd 的 av.rs 新生格式行与 m2 链接 warning/owner 路径即复审 F-05/F-06，已由下方 `a2e82507f4` 跟进修正（该结论以跟进提交的实测为准）。

**F-01 修复/重证**：`unwind_to_invoke` 弹出被调帧后按 `wb_p<param-index>` 取出 mut 终值；对每个 `(caller_slot,value)` 先 `commit_slot_write` 到调用者帧，成功后才 `release_frame_owned_lifo` 与 frame-leave；commit 回 Resource/Infra 时先释放当前帧并把尚未提交的 write-back 交 `drop_owned_reverse`，再返回原终态，不进入语言 catch。新增焦距断言 `owned_mut_writeback_commits_before_the_remaining_frame_sweep` 用 owned `Holder{text Str;n int}` 并断言 lifecycle `Own(Record,Received, root)` 的 event index 小于该 callee 的 `Disown(Swept)` 与 `FrameLeave`，同时 `handled_language_errors=1`、原文 `"owned-boom"`、分配/释放身份相等、`arena.live()=0`；`owned_mut_writeback_commit_fault_finishes_unwound_frame_cleanup` 用 fault seam 遍历可命中写回 commit 的分配点，断言 Infra（非 catch）、handled=0、`assert_released`、帧清完。直接 `cargo test -p ace-av --test conformance plan1087_errors -- --test-threads=1` 16/16 PASS（finished 0.08 s；构建后 command 4.73 s）。最终 ace-av 新两测 exec_time 0.092658/0.086573 s。新 owned 源有意不在 catch 读 `h`（owned `mut` move-in 在该错误边仍触发 verifier `mir.use-after-move`，是已存在边界）；语义观测改为生命周期 event。

**修复后冻结并集（`final-03`，clean `2cdd1b5c8c`）**：10 组一次 `cargo t @groups --prepare-only --out final-03/prepare` exit0、command 327.773 s、preparation 327.318 s、prepared sha256 `57d77429f5a8b3e4835b4ebbde579f27db7578e6800e71664161325da5c61a73`。`run-main10-r3` command exit0、driver 724.086 s、command 726.346 s、`gate_passed=true`、`source_state=prepared=db63f2e6…`；`ace-av` **2623 PASS**（excluded 1 ignored）、`ace-native` 540、`ace-a2x` 713（excluded 15）、`ace-lowering` 12、`ace-source` 1431（excluded 1）、`ace-adapters` 129（excluded 6）、`case-av-language-parity` 753、`case-ac-language-parity` 636、`case-a2r-language-parity` 670、`case-a2py-language-parity` 668；合计 **8175 executed、0 FAIL/ERROR、0 nextest not_run、23 既有 ignored excluded**，四端报告各保留 3104 inventory rows（既有 SKIP 未动）。`run-965` 仍由 `final-03/prepare/prepared-965.json`（sha256 `c8e827b084c03140273909e860f384a9043d2cf0e28127e1311cf709c723686c`，从 10-entry 已验 manifest 的单 965 条目借用 case-av-language-parity 的相同已验 tools/env 派生；未改源/工具）得 **15/15 PASS**、`gate_passed=true`、driver 2.543 s、command 3.138 s。`final-02` 的原始 11-entry 失败日志与 `D-1372-01` 记录保留；本次 10 组 manifest 不包含 965 条目，965 单列。`run-main10-r3/results.json` sha256 `0fd4d5ea260df64e09709c87d4b8057b272bd358c58d164e9f39bdb321df1023`；`run-965/results.json` sha256 `0042ab106417f72211edab16a8e9ec33adbb28c749a002d00f5b804ca8001e49`。

**最终首败/重放（不与 r3 混淆）**：`final-03/run-main10` gate false，`ace-av` 2622 PASS/1 FAIL（`httpclient_1184::plan1369_v05_http_unauthorized_no_request_and_recovery_av`，4.367 s，HTTP 恢复预期 0 得 1）且 `case-a2py-language-parity` 668 executed 中已知 `D-1168-04` 的 `av.parity.1090.typed-handle-return` 打印序 `one\ntwo`→`two\none` FAIL；隔离重放前者用 `target/debug/deps/conformance-f81b4f40e2d14d92.exe` 1 passed（1.19 s test，1.22 s wall；`logs/replay-http.log`），后者 auto-case 选中行 PASS（`logs/replay-a2py-known-flaky.log`，1 PASS + 3103 NOT_RUN）。`run-main10-r2` gate false，仅 `ace-av` `net_extended_1242::net_extended_1242_v02_udp_ipc_dns_sockopt_av_ac_pe` 3.293 s exit5（期望 0），隔离同二进制 1 passed（1.14 s test，1.357 s wall；`logs/replay-net-extended-v02.log`）；其余 9 组 PASS（a2py 亦 PASS）。随后 r3 同 prepared manifest 一次全绿。三个失败均为网络/跨任务时序既有非确定现象，r3 无被改输入；最终工作交付以 r3 的 `gate_passed=true` 为准，首败原样保留。

2026-12-18 · stage: work follow-up（F-05/F-06 后） · PLAN-1372 r1 · outcome: work-owned AC-01..AC-03 pass（待再复审） · next: review · worktree `D:/autostack/.wt/lang-1372/auto-lang` / branch `plan-1372-dev` / HEAD `a2e82507f4cf0b672f95282fdfa917ecaeb601b7`（parent `2cdd1b5c8c`；clean）。**F-05 修复**：仅把 av.rs 新建 `if let Err(outcome) = commit_slot_write(...)` 按 rustfmt 合为单行；`rustfmt --edition 2021 --check --config skip_children=true crates/av-core/src/av.rs` 的 diff header 列表回到既有 `…4534, 4917…`，不再含本修复新行；`plan1087_errors.rs` rustfmt PASS。**F-06 修复**：m2-denominator 的伪 anchor 改为真实文件链接 `[language-feature-matrix.md](../auto-test-case/language-feature-matrix.md)` 的 LFM-12；`D-1372-01` owner 改为实际 `scripts/fixed-tests.py` 与 `scripts/test-groups.toml`。`scripts/spec-lint.py` 复跑为 4 个既有缺 project.md errors / **483 warnings**（无 1372 新 warning；c77 基线亦 483）。`git -c core.whitespace=cr-at-eol diff --check` 0。

**a2e 重新冻结并集（`final-04`，clean `a2e82507f4`）**：10 组一次 `cargo t @groups --prepare-only --out final-04/prepare` exit0、command 301.382 s、preparation 301.075 s、prepared sha256 `86fe50e915109ad059181527bc3ba0f62f2b90d80b3817dc0880428693eb83b2`；`run-main10` command exit0、driver 716.456 s、command 718.589 s、`gate_passed=true`、`source_state=prepared=7383fb78c7779e1b2955f8d626b9392f1cf1c0eb5f8d0c90b50418cff17108e9`：`ace-av` **2623 PASS**（excluded 1 ignored）、`ace-native` 540、`ace-a2x` 713（excluded 15）、`ace-lowering` 12、`ace-source` 1431（excluded 1）、`ace-adapters` 129（excluded 6）、`case-av-language-parity` 753、`case-ac-language-parity` 636、`case-a2r-language-parity` 670、`case-a2py-language-parity` 668；合计 **8175 executed、0 FAIL/ERROR、0 nextest not_run、23 既有 ignored excluded**。`final-04/run-main10/results.json` sha256 `6500191c23c27f95c2a941156ee45f484de2906965c4b269cd4c9b072a897cf1`；新两测 exec_time 0.0875259/0.0843721 s。`final-04/prepare/prepared-965.json`（sha256 `64bbe55f56a62f75cbfebfcb5b08103c46265300fba7f2704da8725861c8714e`，同一派生单 965 条目方式）跑 `run-965` **15/15 PASS**、`gate_passed=true`、driver 2.574 s、command 3.188 s，结果 sha256 `43c2fdbd1fa12da7bc02a1bc597ba95068de3d97241154a173984f0cbaf66643`。`final-04` 首跑无失败；`final-03`（2cdd）的 r1/r2 flaky 首败与 r3 绿、`final-02` 的 11-entry 审计失败和 `D-1372-01` 均保留在旧轮证据与上文，不冒充本冻结提交回放。`final-04` 是 F-05/F-06 后当前冻结身份；T-06 再复审与 T-07 merge/归档/清理 pending。

2026-12-18 · stage: review（final，第三轮） · PLAN-1372 r1 · reviewer_identity: `review-1372` 独立子代理（distinct context；实现/测试/规范/计划只读，不重跑 union/prepare） · reviewed_commit: `a2e82507f4cf0b672f95282fdfa917ecaeb601b7` · review_record_commit: `24eb8597af2be3d53d4451a1157db6852d24b034`（docs-only 新增 [plan-1372.md](../../reviews/plan-1372.md)） · outcome: **final pass** · next: merge（T-07）。F-01..F-06 全部关闭、无新 finding；AC-01..AC-04 与 SD-01..SD-06 PASS；AC-05 留 merge。独立核对 `final-04` 原始 JSON/日志/receipts/hashes（`86fe50e9…` prepared、`6500191c…` main10 results、`64bbe55f…` prepared-965、`43c2fdbd…` 965 results，source_state `7383fb78…`），新两测 0.0875259/0.0843721 s；A2R/A2PY 保留产物直接 `value:42 exit0`。review 限制：未重跑 union/prepare；历史 `final-02` 11-entry 审计失败与 `final-03` 首败/r3 绿保留，`D-1372-01` 仍 OPEN 交 owner。

2026-12-18 · stage: merge / landed（T-07） · PLAN-1372 r1 · outcome: pass（代码/规范/复审/归档进行中，清理见后续收据） · master fast-forward `a5ddc38872→5c3f0d1b2f`（`git merge --ff-only plan-1372-dev` exit0，无 merge commit；工作树未改）。复审时 `reviewed_commit` 为 `a2e82507f4`（其 review commit `24eb8597af`）；rebase 映射（`git range-diff e361073e5a..24eb8597af a5ddc38872..HEAD`）为 `a2c272919b→d61b401d34`、`c77f909ff3→09a8f70dfe`、`2cdd1b5c8c→4ba46f04c4`、`a2e82507f4→72cb95aa0b`、`24eb8597af→5c3f0d1b2f`；唯一内容差异是把 1371 的归档链接保留为 `../../plans/archive/1371…`（冲突解决）并结合 master 上下文，无代码/测试语义变化。`a2e` 是复审绑定身份；主线采用身份为 `5c3f0d1b2f`，不得混写。

**merge-owned 最终并集（`merge-01`，rebase 后的 clean `5c3f0d1b2f`）**：10 组 `cargo t @groups --prepare-only --out merge-01/prepare` exit0、command 325.529 s、preparation 325.246 s；prepared sha256 `57bc25c28e1513f892709d15ec403f1229e4b2a5d3b9cb919993fe0544605330`；`--run-prepared` `run-main10` command exit0、driver 727.049 s、command 729.480 s、`gate_passed=true`、`source_state=prepared=e0a03c114a4409573dc3dfb612708b2e13811129de1ac57943361cf161285a42`。各组：`ace-av` **2624 PASS**（较 final-04 +1，来自主线 1374 的 `foreign_exec::tests::async_wait_submit_rejection_releases_registry_and_port_once`；excluded 1 ignored）、`ace-native` 540 PASS、`ace-a2x` 713 PASS（excluded 15 ignored）、`ace-lowering` 12 PASS、`ace-source` 1431 PASS（excluded 1 ignored）、`ace-adapters` 129 PASS（excluded 6 ignored）、`case-av` 753 PASS、`case-ac` 636 PASS、`case-a2r` 670 PASS、`case-a2py` 668 PASS；合计 **8176 executed、0 FAIL/ERROR、0 not_run、23 既有 ignored excluded**。四端报告各保留 3104 rows，既有 SKIP 不动；新两测 0.087881/0.085321 s，全部新测 <0.1 s。`run-main10/results.json` sha256 `808869a4f3d68a8e2303e4aac7d120e1be9fff1d09c442c9e6240809280453f2`。`merge-01/prepare/prepared-965.json`（sha256 `baf9316498bf9fc41aae1e41266b0fdace1ac096351015b9ac94e7590ad5b057`，沿用 D-1372-01 已披露的派生单条目方式）`run-965` **15/15 PASS**、`gate_passed=true`、driver 2.645 s、command 3.261 s；结果 sha256 `965a18646ea929060070dafe3e6bf35c138d602b5705c6cf0ba3b2b3d24e58de`。`final-04` 是 review-bound 工作证据，`merge-01` 是为主线整合后的最终证据；`final-02` 11-entry 审计失败、`final-03` r1/r2 flaky 首败与 `D-1372-01` 均保留。

**交接与批量**：1374 已归档并以 PLAN-1374 T-03/正式复审接收 1372 的非语言错误分类（其 `c546491ea83` 已含宿主/平台拒绝测试；不重收活跃事项）；1375 的 §9 已追加 from PLAN-1372 的 received handoff（语料 47 文件/821 Case/3104 行、AV 753/AC 636/A2R 670/A2PY 668+2S、新例 check 与 D-1372-01 限制）。批量：1372 不是 10 的倍数，亦不冒充里程碑批次；主 `.last-batch-regression.json` 的 covered 仍以各自批次为准，不触发 `cargo t all`。

2026-12-18 · stage: merge / archived（T-07 收尾） · PLAN-1372 r1 · outcome: delivered · archived path `docs/plans/archive/1372-m3-error-unwind-and-writeback.md`（`git mv` 后本地链接按新深度改写）。清理收据：最终并集/复审/报告、规范与债务摘要已折叠进本 §9 与 [plan-1372 报告](../../reports/plan-1372.md)；`wt-guard.ps1 D:/autostack/.wt/lang-1372/auto-lang` exit0 输出 `clean — …下无任何 reparse point`，`git worktree remove` exit0，`git branch -d plan-1372-dev` 输出 `Deleted branch (was 5c3f0d1b2f)`，空组目录 `D:/autostack/.wt/lang-1372` 删除；唯一材料 scope `D:/autostack/plan-artifacts/plan-1372/`（核实绝对路径后）整目录删除：**65,818 files / 33,925 dirs / 8,686,529,524 bytes / 0 reparse points / 0 links**，`Test-Path` 为 False；无其他散落输出，无保留 hold。`D-1372-01` 是具名 OPEN 基础设施债（owner/关闭条件在 KNOWN-DEBT），不持有原始材料；`D-1145-05`、`D-1163-02` 已关闭。`.retention/policy.json` scope 记 `deleted-at-merge (no holds)` 并保留文件/目录/字节计数；不触发批量回归（1372 非 10 的倍数且非里程碑）。

## 10. 待澄清事项

若可变参数的错误写回与已发布合同冲突，提交最小输入、双方输出及规范位置给语言负责人裁定。不得自行改为回滚语义或删去原 A2R 检查。
