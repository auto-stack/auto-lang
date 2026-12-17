---
plan_id: PLAN-1371
status: drafting
feature_name: M3 W4 A08b · 生成器挂起、移交与关闭
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-17
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-av, auto-ac, auto-a2r, auto-test-case]
current_step: 0
total_steps: 7
---

# [PLAN-1371] M3 W4 A08b · 生成器挂起、移交与关闭

## 0. 变更摘要

对生成器的创建、产出、移交、关闭与异常做可复验的生命周期检查。逐行复证 D-1163-02 的三条 1089 记录，另查直接 AC 的 close-finally-once 跳过。

## 1. 目标

生成器停止后不再推进。已交出的拥有值归调用方，未交出的资源随最后一个合法持有者回收。正常耗尽、提前退出与关闭失败都有可区分的观察。

## 2. 架构方案

从 `crates/core/src/source/agg_lower.rs` 的 `build_all_generator_fns`、`clear_generator_fields` 查状态分支、保存字段、移动和清理。将生成的迭代器行为与 AV、直接 AC、A2R 真正消费结果配对。先判绑定或降层错误，再查单端运行库。

## 3. 技术栈

Auto ~Iter、Rust、Typed MIR、AV、Windows x64 PE、A2R。 采用本仓锁定的工具链与 [固定测试组](../../scripts/test-groups.toml)。复用已注册测试和真实产物，新增夹具在 §5 标为拟增。

## 4. 需求分析与背景调查

依据 [Design 78 §10](../design/78-v06-aace-and-product-architecture.md#m3-wave4)、[A08b 主排期](../design/strategy/v06-m3-wave45.md#a08b)、[规范总览](../specs/overview.md)及[数据资源合同](../specs/auto-ac/data-resource-contract.md)、[语言矩阵](../specs/auto-test-case/language-feature-matrix.md)、[1364](archive/1364-m3-generic-constraint-composition.md)。规划基面 `bd3845a36f`，实测另记采用提交。

`crates/auto-lang/test/cases/language/14_generators/yield-close.case.ad` 有 29 例，AV/A2R 各 29 启用，直接 AC 28 启用、1 跳过。三条历史 trap 现在均声明 `ac/mir-native-language-v1` 和 exit 42。检查原始 PE 回执后再更新台账。

**前置与分工**　可独立开始，主写 14_generators、`crates/av/tests/cases/aggregates_m2_965.rs` 与生成器降层。1372 核通用错误写回，1370 核调度取消，提前交关闭失败的最小样本。 按[共享文件顺序](../design/strategy/v06-m3-wave45.md#writers)办理。用户已授权本轮设计与立项，分派实施后仅在 auto-lang 本案范围工作。其他仓只读核对，需改动时交责任仓。

## 5. 详细设计

### 5.1 建立状态表

从 `m2_v03_generator_lazy_suspend_finally_and_idempotent_close` 取原样本。构造完成时事件表为空。首次 next 后只有 1，前两个值 0、10。显式 close 两次，随后 next 取缺省 -1，事件只有 [1,99]。另一个循环在 20 处 break，已累加 10，第二份事件同为 [1,99]。原程序返回 20。

拟增交错对照。并存两个迭代器 A、B，分别持有两个列表。A 产出一个值后停住，B 耗尽，回读 A 的第一个值，再关闭 A。确认两个列表及清理次数互不影响。若需要观察释放，参照原测试宿主拿到真实资源计数或分配/释放记录，独立观察调用方持有期间与最终销毁后。仅看到 finally 标记无法证明对象已释放。

### 5.2 三条必须逐项复查的历史差异

在原作者中按 `av.parity.1089.` 加下列后缀检索。分别跑 AV、AC、A2R，已有 A2PY 行受共享降层影响时一同重放。保存每条检查的原始退出、stdout、对应预期与实际产物身份。

| 后缀 | 关键区分 |
|---|---|
| `owned-list-items` | 两次 next 移出不同列表，后两次 None，close 后再从 a、b 取出 twenty 和 twenty-two。返回 42。若值失效先查移出后清字段顺序。 |
| `payload-owner-early-stop` | 按顺序消费 Row(first)、Row(second)，恰好两次后退出，40+2。第三步的 fail 必须不可达。 |
| `cancel-during-suspension` | 只打印前两个文本然后 break，返回 42，严禁出现 unexpected-after-cancel。这里实际覆盖循环提前退出，外部任务取消另由 1370 取证。 |

### 5.3 关闭失败和降层边界

复用 `close-throws-then-terminal`、`closed-before-first-next` 与 `crates/native/tests/cases/control_effects_965.rs` 的三类关闭路径。区分关闭异常首次传播、重复关闭不重放、初始化前关闭不运行主体。对 `close-finally-once` 单独用原模块全局计数器重现绑定问题，核 `source.nested-fn-no-capture` 的来源。用显式事件表做合法对照，不能用它替换原例。若消除根因，先在隔离副本验证原输入，再更新原跳过和分母。保留 `borrow-crosses-yield` 等拒绝。

**合入交接**　给 1372 交关闭中失败的顺序，给 1375 交三行复证以及独立 SKIP 的身份和处置。D-1163-02 的脚本行由 1372 签。 同步[总表](../design/strategy/v06-m3-delivery-roadmap.md#wave-4)与[本案排期](../design/strategy/v06-m3-wave45.md#a08b)的状态、提交和归档链接。

### 规范增量

下表为拟沉淀项。独立复审核实后按实填前置元数据。若仅补证据而无合同变化，记录对应原因，不扩展后端承诺。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-av/language-parity.md` | 补充迭代器交错与调用方持有的关闭轨迹 | 区别事件与资源证据 | AC-01、AC-02 |
| SD-02 | modify | `docs/specs/auto-test-case/language-feature-matrix.md` | 更新 LFM-11 的三行差异和单条跳过 | 按后端保留适用性 | AC-03 |

## 6. 测试设计

**全部待执行。** V-01～05 由 work 执行，review 独立复核，merge 核冻结输入与适用并集。§5 的完整路径及精确值是相应检查的一部分。

| ID | 输入与实际入口 | 应观察的结果和反控 | 验收 |
|---|---|---|---|
| V-01 | 965 的 lazy/next/close 与新双实例 | §5.1 返回 20。交错消费不互改，A 的值在关闭后仍可读 | AC-01 |
| V-02 | 1089 三个原始 Case | 分别核真实 42、完整文本与终态。历史 70 必须有新证据才能改记 | AC-02 |
| V-03 | 关闭前未启动、显式重复关闭、break、drain 失败 | 每条按原样本查清理次序与错误次数，禁止吞错或再推进 | AC-01 |
| V-04 | 全局 closed 与事件表对照、悬挂借用 | 支持例关闭一次。若原生仍拒绝须定位原阶段，非法借用仍拒绝 | AC-03 |
| V-05 | 改变一个产出文本或 break 次数的隔离对照 | 原 oracle 应识别错误值或第三次 fail，恢复后原例通过，核资源归零 | AC-02 |

### 操作顺序

在本案专树按[执行指南](../guides/m3-wave45-execution.md)第 1 节设置 `$plan = 1371` 和独立新轮次 `$P`。先在同一 PowerShell 会话载入[单例函数](../guides/m3-wave45-execution.md#probe)。

```powershell
cargo t ace-av --prepare-only
if ($LASTEXITCODE) { throw 'prepare focused group' }
cargo t ace-av --test-name m2_v03_generator_lazy_suspend_finally_and_idempotent_close --out "$P/focus-1"
if ($LASTEXITCODE) { throw 'inspect focus-1' }
cargo t ace-av --test-name m2_v08_close_fail_on_break_and_explicit_close --out "$P/focus-2"
if ($LASTEXITCODE) { throw 'inspect focus-2' }
$groups = @('case-av-language-parity','case-ac-language-parity','case-a2r-language-parity')
cargo t @groups --prepare-only --out "$P/prepare"
if ($LASTEXITCODE) { throw 'inspect preparation' }
Invoke-M3LanguageProbe 'av.parity.1089.owned-list-items' ac
```

沿用上述函数，切换 `av`、`a2r` 和其他两个完整 Case ID。直接 AC 核 `mn-probe-receipt.json` 和产物退出。另跑 `ace-av`、`ace-native`、`ace-a2x` 的适用完整职责组，独立准备 `case-ace-m2-control-effects-965`。若改共享降层，补 `ace-source`、`ace-lowering` 和 `case-a2py-language-parity`。

按[指南 §3](../guides/m3-wave45-execution.md#gates)执行同一 `$groups` 的 `--run-prepared`。改过输入或切换提交必须使用新的准备轮次。定向命中、完整组、首次失败、重放、未执行与排除分开核算。Windows 不执行 Linux 或 WSL 腿。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、03 给出状态次序、每实例独立回收和错误终态。 |
| AC-02 | work | V-02、05 三条逐端实跑，移交和误推进均有反例。 |
| AC-03 | work | V-04 原始全局输入与借用边界可复验，更新有事实依据。 |
| AC-04 | review | 复核首个 next 前后、关闭后的读及异常路径，查重复释放和错误跳过。 |
| AC-05 | merge | 冻结变更的消费者全验，三条债务逐行交接，无未经批准的缺口。 |

## 8. 执行步骤

预定 `plan-1371-dev`，按仓内分组布局使用 `D:/autostack/.wt/lang-1371/auto-lang` 或宿主已关联的本案专树，已有树不重复创建。主检出更新本文件。登记 `D:/autostack/plan-artifacts/plan-1371/`，任务系统如有则沿用下列 ID。

- [ ] T-01 · work · 清点 29 例，复跑三条直接 AC 与 AV/A2R，核实际产物（V-02，AC-02）。
- [ ] T-02 · work · 接 T-01，在 aggregates_m2_965.rs 补双实例与最终持有者断言（V-01，AC-01）。
- [ ] T-03 · work · 接 T-02，沿 agg_lower.rs 修已证实的移交或关闭问题，核第三次推进负控（V-03、05，AC-01、02）。
- [ ] T-04 · work · 接 T-01，隔离重放全局与借用样本，记录绑定根因及跳过处置（V-04，AC-03）。
- [ ] T-05 · work · 接 T-03、04，按影响重测全部相关组，提交给 1372 和 1375 的逐行记录（V-01～05，AC-01～03）。
- [ ] T-06 · review · 接 T-01～05。独立核原始输入、实际路径、反例与每项 AC，按 §7 的 AC-04 专查易误判处。记录遗漏、未解项、格式和告警、SD 范围及复审提交。有缺口退回对应任务。
- [ ] T-07 · merge · 接 T-06。按 AC-05 验冻结并集与交接，核主线采用身份、规范、归档和链接，按 AGENTS 处理材料、登记、守卫扫描与专树。按批量台账核是否到期，单实例错开其他 Agent。

## 9. 复审记录

2026-12-17 · stage: new · PLAN-1371 r1 · outcome: pass · next: work（T-01 对照三个历史 ID）。仅完成规划核查，未建实施树，V 项、独立复审和合并均未执行。执行时按 [§4 交接格式](../guides/m3-wave45-execution.md)记录各轮实测、首败和未验项。

## 10. 待澄清事项

生成器原有关闭语义已定。扩大直接 AC 的全局捕获范围须由前端与原生负责人确认，既有承诺内的缺陷回原实现，不得自行增加跳过。
