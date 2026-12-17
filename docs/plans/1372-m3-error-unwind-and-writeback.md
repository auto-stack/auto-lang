---
plan_id: PLAN-1372
status: executing
feature_name: M3 W4 A08c · 跨帧错误、写回与清理
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-18
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-av, auto-ac, auto-a2r, auto-test-case]
current_step: 0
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

依据 [Design 78 §10](../design/78-v06-aace-and-product-architecture.md#m3-wave4)、[A08c 主排期](../design/strategy/v06-m3-wave45.md#a08c)、[规范总览](../specs/overview.md)及[原生异常协议](../specs/auto-ac/native-scheduler-and-unwind.md)、[1145 原始复现](archive/1145-ace-a2r-language-corpus-parity.md)、[1226 复验](archive/1226-ace-av-and-fixed-gate-closure.md)。规划基面 `bd3845a36f`，实测另记采用提交。

13_errors 的 24 例已声明 AV、直接 AC、A2R。D-1145-05 的最小源当前保存在 `crates/a2x-worker/tests/cases/lang_a2r_1115.rs::v1145_cross_call_finally_cleanup`。其历史 AV 得 0，A2R 得 42。公共组未覆盖这个额外样本。D-1163-02 的脚本行在 10_dynamic。

**前置与分工**　T-01 可立即做。主写 `crates/av/tests/cases/plan1087_errors.rs` 和 10、13。改 av.rs 前接 1370 的实际修改，涉及生成器降层先接 1371。无交叉可并行。 按[共享文件顺序](../design/strategy/v06-m3-wave45.md#writers)办理。用户已授权本轮设计与立项，分派实施后仅在 auto-lang 本案范围工作。其他仓只读核对，需改动时交责任仓。

## 5. 详细设计

### 5.1 精确复现与归因

1. 从 `v1145_cross_call_finally_cleanup` 逐字取源，保留 `inner(t.mut)`、`middle(t.mut)`、`fail("deep-boom")` 与两层 finally。外层以 Trace(0) 进入。inner 将 n 改为 n×10+1，middle 改为 n×10+2，外层 catch 应读 12 并返回 42。A2R 必须经过 rustc 且实际输出 `value:42`。确认测试没有因缺工具提前返回。
2. 在 `plan1087_errors.rs` 用 `lower`、`load` 及原执行辅助函数跑同源，记录到达的 handler、n、原错误位置、调用帧与分配释放。增加可辨别错误次序的近邻，将内层 1 改为 3，预期 32。另作正常返回、仅内层写入和 catch 后第二次调用，防止重复写回、只处理最外层或按字面量特判。
3. 若 n 为 0、1、2、21，按内层写、离帧、外层 finally、外层离帧、catch 顺序记录首个偏离。核参数映射、别名、临时值及销毁先后，先比较正常返回再确定修复位置。不得把失败调用的 result slot 当作成功结果写回，也不能把所有 locals 无差别发布。
4. 先保留 A2R 原专测。在受支持端通过后，拟将跨帧样本增加到 `crates/auto-lang/test/cases/language/13_errors/catch-finally.case.ad`，独立列值和诊断。直接 AC 先核真实支持。若有合同争议按 §10 处理。

### 5.2 另外两种错误不可混用

脚本 `10_dynamic/objects-null.case.ad` 中 `av.parity.1084.boxed-nil-arithmetic-script-catch` 保留虚拟 `errors.as`。缺值为 null，计算加一触发错误，只有命中原文 `TypeError: unsupported operand type(s) for +: 'NoneType' and 'int'` 才返回 42。对照修改 catch 比较文本应得到 0。AC 如退出 70 查 trap、装箱和分发，不能修改预期接受 70。

`13_errors/uncaught.case.ad` 对照捕获与未捕获。按端保留原 message、诊断码和阶段。直接 AC 的未捕获错误须同时有认证尾行和对应退出。普通业务 return 73 或孤立 stderr 不能冒充。错误起点用 `rethrow_keeps_original_index_error_span` 核实。

**合入交接**　向 1374 交宿主失败边界，向 1375 交双层写回与脚本逐端结论。只更新 D-1163-02 的脚本行，合并时核 1371 的另三行。 同步[总表](../design/strategy/v06-m3-delivery-roadmap.md#wave-4)与[本案排期](../design/strategy/v06-m3-wave45.md#a08c)的状态、提交和归档链接。

### 规范增量

下表为拟沉淀项。独立复审核实后按实填前置元数据。若仅补证据而无合同变化，记录对应原因，不扩展后端承诺。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-av/language-parity.md` | 补已验证的错误路径写回、来源与帧终态 | 区分成功返回值和已生效的写入 | AC-01、AC-02 |
| SD-02 | modify | `docs/specs/auto-test-case/language-feature-matrix.md` | 修订 LFM-12 与脚本差异逐端状态 | 防止专测遗漏 | AC-03 |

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

在本案专树按[执行指南](../guides/m3-wave45-execution.md)第 1 节设置 `$plan = 1372` 和独立新轮次 `$P`。先在同一 PowerShell 会话载入[单例函数](../guides/m3-wave45-execution.md#probe)。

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

按[指南 §3](../guides/m3-wave45-execution.md#gates)执行同一 `$groups` 的 `--run-prepared`。改过输入或切换提交必须使用新的准备轮次。定向命中、完整组、首次失败、重放、未执行与排除分开核算。Windows 不执行 Linux 或 WSL 腿。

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

- [ ] T-01 · work · 从 1145 的现有 A2R 源复现双端，定位差异，再跑原脚本（V-01、03，AC-01、03）。
- [ ] T-02 · work · 接 T-01，在 plan1087_errors.rs 补 32、正常返回与失败重试近邻，沿 unwind_to_invoke 核写回（V-01、02，AC-01）。
- [ ] T-03 · work · 接 T-02，修复已定位根因，补未捕获、重抛和宿主分类，交 1374（V-04、05，AC-02）。
- [ ] T-04 · work · 接 T-01，独立核脚本、直接 AC 和合法对照，按实际支持补作者行（V-03，AC-03）。
- [ ] T-05 · work · 接 T-03、04，核 24 例增量、专测、释放及组结果，交差异表（V-01～05，AC-01～03）。
- [ ] T-06 · review · 接 T-01～05。独立核原始输入、实际路径、反例与每项 AC，按 §7 的 AC-04 专查易误判处。记录遗漏、未解项、格式和告警、SD 范围及复审提交。有缺口退回对应任务。
- [ ] T-07 · merge · 接 T-06。按 AC-05 验冻结并集与交接，核主线采用身份、规范、归档和链接，按 AGENTS 处理材料、登记、守卫扫描与专树。按批量台账核是否到期，单实例错开其他 Agent。

## 9. 复审记录

2026-12-17 · stage: new · PLAN-1372 r1 · outcome: pass · next: work（T-01 从 1145 源开始）。仅完成规划核查，未建实施树，V 项、独立复审和合并均未执行。执行时按 [§4 交接格式](../guides/m3-wave45-execution.md)记录各轮实测、首败和未验项。

## 10. 待澄清事项

若可变参数的错误写回与已发布合同冲突，提交最小输入、双方输出及规范位置给语言负责人裁定。不得自行改为回滚语义或删去原 A2R 检查。
