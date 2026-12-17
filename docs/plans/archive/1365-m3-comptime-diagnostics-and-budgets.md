---
plan_id: PLAN-1365
status: archived
feature_name: M3 W3 A06d · 编译期求值、错误定位与资源预算
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-17
plan_revision: 2
supersedes_spec_components: [LFM-15@v0.6-m3]
new_spec_components: [source-query-integration@plan-1365-sd02]
touched_goals: [M3-W3-A06d]
affects: [auto-cte, auto-av, auto-test-case]
current_step: 7
total_steps: 7
---

# [PLAN-1365] M3 W3 A06d · 编译期求值、错误定位与资源预算

## 0. 变更摘要

r2 · 补编译期分支筛选、能力撤销、同服务重试和预算诊断的独立判据。 保留 T-01～07、V-01～05 和原 AC、SD 的对应关系。

沿装配选择、编译期服务和程序执行三个阶段检查错误。优先验证同一份源码在能力撤销、目标变化、预算耗尽和修复后的行为。

## 1. 目标

合法常量在编译期产生并由真实产物使用。无权求值、超预算或非法类型在正确位置拒绝，失败后不复用旧值，不把编译期调用推迟到运行期。

## 2. 架构方案

`crates/core/src/source/packages/binding.rs` 的装配选择接 `crates/source-cte/src/product.rs::prepare_auto_ct`，在 `schedule.rs` 调度真实求值。核服务返回、替换后的受检表达式、诊断与最终产物。用 `crates/av/tests/cases/plan966_ct_product.rs` 区分编译期事实和运行期日志。

## 3. 技术栈

Auto 装配指令、`#{…}`、ACE source-cte、AV、Rust、受检代码生成。普通开发基线为 Windows x64 MSVC。Linux 证据由专用 Linux 环境提供，Windows 不执行 Linux 或 WSL 用例。

## 4. 需求分析与背景调查

依据 [Design 78 §9](../design/78-v06-aace-and-product-architecture.md#m3-wave3-language)、[M3 W3 总表](../design/strategy/v06-m3-delivery-roadmap.md#wave-3)、[A06d 分工](../design/strategy/v06-m3-wave3-language.md#a06d)、[仓库概览](../specs/overview.md)和[语言矩阵](../specs/auto-test-case/language-feature-matrix.md) LFM-15。专项合同见 [language-parity](../specs/auto-av/language-parity.md)、[source-query-integration](../specs/auto-cte/source-query-integration.md)、[frozen-cache](../specs/auto-cte/frozen-cache.md)。

r1 取材于本仓 `fe9e44d049`。r2 在 `5a6f479f5c` 核过以下文件与入口。16_comptime 有 21 例，直接 AC 对 `1091.readonly-module-value` 保留一条跳过。1091 已有能力、帧上限、装配循环和类型反例。需要跨阶段组合、源位置和连续请求的复验。

**并行与授权**　`source-cte` 和 16_comptime 可独立开发。先以已有 `same<int>` 运行。仅当增加新泛型组合才接 [PLAN-1364](1364-m3-generic-constraint-composition.md) 的具体实例。包绑定文件按 [PLAN-1366](1366-m3-package-identity-and-visibility.md)、[PLAN-1367](1367-m3-global-initialization-and-ownership.md) 的交接排队，避免整案互等。

本轮仅细化计划。实施时先核主检出当前授权和采用提交。1362、1363 已归档，参照 [1363 最终记录](archive/1363-m3-call-defaults-and-closures.md#9-复审记录)，使用本树的实际分母。未获跨仓改动授权。

## 5. 详细设计

1. 建立三段观测点。先对 `#in` 的选择与未知目标事实定位，再核选中 `#{…}` 的服务请求和受检常量，最后核输出。选中与未选中分支使用同一个语法合法、求值会被拒绝的调用。
2. 在同一服务或缓存作用域按允许、拒绝、恢复的顺序切换，输入只改一个因素。记录能力、依赖和目标事实是否参与有效性判断。成功产物须能追到本次请求，重试后不遗留上次的诊断或输出。
3. 复用现有预算机制。对比有基例的有限递归与无基例、预算内外装配及不允许的 IO。核主诊断、具体源码文件和区间、受控结束、无新可用产物。运行期日志宏与编译期错误分开检查。

### 5.1 先在已有入口建立对照

从 [1091 作者文件](../../crates/auto-lang/test/cases/language/16_comptime/evaluation-macros.case.ad) 查 `av.parity.1091.` 加下表后缀。先复制测试结构到本案的新 ID，保留原例不动。只有增加长期公共用例时才改作者文件。检查服务内部状态的断言放 Rust 测试，不给产品代码加诊断输出。

| 先读的文件 | 复用哪一处 | 适合回答的问题 |
|---|---|---|
| [source_ct_936.rs](../../crates/core/tests/cases/source_ct_936.rs) | `parse_hash_expr_with_capability`、`hash_rejected_without_capability`、`unserved_hash_binds_then_rejects_at_typecheck` | 源码是否按正确能力进入，未服务的表达式在哪个阶段拒绝 |
| [architecture_941.rs](../../crates/source-cte/tests/architecture_941.rs) | `CtService::new(MemoryEnvelopeSink::new())`、`compile`、`owner`、`snapshot` | 如何在同一服务里提交不同请求，核执行日志、缓存命中与实际 AV 入口值 |
| [product.rs](../../crates/source-cte/src/product.rs) | `prepare_auto_ct` 的能力检查、`serve_program` 与 `substitute_program_in_place` | 普通 Auto 是否先做准入，再服务、再替换。此入口原地改写 Program |
| [plan966_ct_product.rs](../../crates/av/tests/cases/plan966_ct_product.rs) | `p966_ct_generated_declarations_change_end_results`、`p966_ct_statements_and_macro_run_on_av_native_rust_c_py` | 选择是否改变了实际声明，宏和输出是否到达真实消费者 |

941 的 `compile` 使用标量入口且写死了能力，不能靠重复调用该 helper 证明普通 Auto 的撤权。复用它的计数读法，为允许和拒绝显式传不同 caps。若只改变 caps，源码、虚拟路径与其余输入必须完全相同。

### 5.2 T-01、T-02 · 先跑一次合法，再只改一个因素

1. 用 `real-cte-call` 的 `sum(20,22)` 取 42。第二份输入只把 22 改为 23，预计 43。对照 `concrete-generic` 中 `same<int>(42)`。在服务前后检查对应表达式位置。成功时应能看到服务前的 hash site 和服务后的常量，执行产物期间无新增 CT 求值。不能只断言生成的文本里含有数字 42。
2. 以 `assembly-condition` 的合法 `#if` 双声明为模板。两个分支各定义同名的 `answer`。一支直接返回 42，另一支用 `compile-time-io-denied` 的 `#{ helper() }`，helper 体内原有 `print(42)` 保持。只切换选择条件。选中常量分支时不得收到拒绝或打印 42。选中另一分支时应在求值期拒绝，程序入口不执行。
3. 若两份都报重复定义，查装配筛选是否先发生。若两份都返回 42，查是否错误沿用上一次的输入或旧值。若合法分支正确而错误分支在运行时打印，追服务前的 site 集合和替换结果。以 `unknown-target-fact` 单独核选择阶段错误。
4. 用前置空行或注释将错误位置后移，再核首诊指向该文件的表达式或原错误记号。诊断给字节区间时从原始 UTF-8 字节切片回读。内部 `Stage::Bind` 与公共 Probe 的 `resolve` 分两列，不能改期望把两者写成相同字符串。

### 5.3 T-03、T-04 · 同一服务内的恢复顺序

复用一个服务实例。**每一步重新解析原源码或从未服务的 Program 克隆**，避免上次已替换的表达式令下一次直接走无 site 的成功分支。每步记调用前后 `counters()`、`exec_log()` 的差值及该次返回。缓存命中和重新计算均可按既有合同成立。

| 请求 | 输入与最小变化 | 断言 |
|---|---|---|
| A | 明确带 `ac.source.cte.scalar/v1`，`#{ 40 + 2 }` | 得到 42。保留原程序和成功结果 |
| B | 只撤上面的 capability | `source.cte.capability`，不进入服务求值，不产生新可执行结果 |
| C | 恢复能力，原字节不变 | 再得 42。只能使用本次有效的产物，不能沿用 B 的错误 |
| D | 只改变常量 2 → 3 | 得 43。若返回 42，核 key、依赖和替换位置 |
| E | 同服务提交失败输入，再重试 D | 原错误不得污染下一请求。另设全新服务跑 D 核结果一致 |

分别重放 `compile-time-frame-budget`、`assembly-loop-budget` 和 `compile-time-text-boundary`。装配循环用原 `0..1025` 超限例和小范围合法例。递归先做有基例的小输入再用无基例原例。不要扩大预算、等待进程超时来冒充 `cte.resource/Frames`。将 `runtime-log-streams` 的 stdout 三行 `[DEBUG] value`、`[INFO] i`、`[WARN] w` 与 stderr 一行 `[ERROR] e` 逐流比较，核行序和换行。`readonly-module-value` 的直接 AC 原有跳过单列。

**路线交接**　错误归因按装配、CT 服务、后端分别交 A09，异步和 FFI 不在此处新增能力。合入后更新 [W3 语言排期](../design/strategy/v06-m3-wave3-language.md#a06d) 和总表链接。

### 规范增量

下列为拟交付增量。复审按实际变更核对文档路径和影响字段，同一规范分段接续，实跑数字留在本计划。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/language-feature-matrix.md` | LFM-15 从单次求值扩至目标变化、能力撤销、预算和恢复 | 暴露复用误判 | AC-01、AC-02、AC-03 |
| SD-02 | modify | `docs/specs/auto-cte/source-query-integration.md` | 在服务输入与消费者间补可重放的拒绝、恢复及源码位置对照 | 区分服务与运行时错误 | AC-02、AC-03 |

## 6. 测试设计

**读法**　先看 [执行指南](../guides/m3-wave3-language-execution.md#groups) 和本案 §5。按 T-01～04 分开做对照，T-05 汇总。不要整段无条件运行。下方 `$P` 使用计划材料目录下的示例轮次，执行时换成未占用的新轮次。

以下均为待执行项。下列命令列出一个原例及完整公共组。按同一命令替换 Case 和目标，在独立子进程使用本次清单的工具。首次失败先保存原结果，修复后重建清单并换用新输出目录。

| 编号 | 输入与入口 | 必须观察到的结果 | 验收 |
|---|---|---|---|
| V-01 | `real-cte-call` 与 `concrete-generic`，将 20+22 的后一输入改成 23 | 先得 42 后得 43，`same<int>(42)` 得 42。受检值与产物一致，运行时未再执行 CT 服务 | AC-01 |
| V-02 | 变更装配分支选择、`unknown-target-fact` 与选中非法调用 | 未选中分支无求值副作用。未知事实 `resolve/source.cte.in-name`，选中非法调用指向该调用，不能沿用旧分支值 | AC-01、AC-02 |
| V-03 | `capability-revoked` 与 `compile-time-io-denied`，再恢复合法调用 | 分别为 `resolve/source.cte.capability`、`resolve/cte.capability/denied`。无外部写入或运行期回退。恢复后正确重算或命中有效结果 | AC-02、AC-03 |
| V-04 | `compile-time-frame-budget`、`assembly-loop-budget`、`compile-time-text-boundary` 及预算内成功对照 | 分别保持 `cte.resource/Frames`、`source.cte.in-budget`、`cte.type/value-domain` 的 resolve 拒绝，非进程超时。合法输入能继续服务 | AC-02、AC-03 |
| V-05 | 同进程依次提交成功、无效、修正源码，重放 `readonly-module-value` 与日志宏 | 无效请求不发布旧值，修正后的值和位置随输入变化，运行日志按原流与次数出现。AC 的原跳过单列 | AC-03 |

**第一轮定向。** 在已登记的 `$P` 下使用未占用的子目录。先查已有测试是否被发现，再改输入。每条命令单独看退出码，非零先核原始报告。修改源码或更换提交后按新轮次重新确认准备身份。

```powershell
$P = "D:/autostack/plan-artifacts/plan-1365/auto-lang/before-01"
cargo t ace-source ace-comptime ace-av --prepare-only
cargo t ace-source --test-name source_ct_936 --out "$P/ct-source"
cargo t ace-comptime --test-name ordinary_source_cold_hit_and_callee_edit_observations_941 --out "$P/ct-service"
cargo t ace-av --test-name plan966_ct_product --out "$P/ct-product"
```

新增服务测试可取唯一名称片段 `plan1365_ct_recovery`，注册在已执行的测试目标里后再用 `cargo t ace-comptime --test-name plan1365_ct_recovery --out "$P/ct-recovery"`。先确认匹配测试非零。若测试写在 `crates/av` 则改用 `ace-av`。下方三端示例中的最后一行留到核对原始报告后运行。T-05 还需运行 §6 末尾所列的实际职责组。

```powershell
# 沿用本轮 $P。修改后重新准备时，先将 $P 换成新的轮次。
$groups = @('case-av-language-parity', 'case-ac-language-parity', 'case-a2r-language-parity')
cargo t @groups --prepare-only --out "$P/prepare"
if ($LASTEXITCODE -ne 0) { throw "prepare failed" }
pwsh -NoProfile -Command {
    param($root, $caseId, $lane)
    $m = Get-Content -Raw -LiteralPath "$root/prepare/prepared.json" | ConvertFrom-Json -AsHashtable
    $rows = @($m.invocations | Where-Object target -eq $lane)
    if ($rows.Count -ne 1 -or !$rows[0].tool_env.AUTO_FIXED_CASE_PARENT) { throw "missing case entry" }
    $env:AUTO_TEST_DOMAIN = $rows[0].domain
    foreach ($item in $rows[0].tool_env.GetEnumerator()) {
        [Environment]::SetEnvironmentVariable($item.Key, $item.Value, "Process")
    }
    & $env:AUTO_FIXED_CASE_PARENT identity-inventory --suite $rows[0].suite
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    & $env:AUTO_FIXED_CASE_PARENT run --suite $rows[0].suite --case $caseId --target $lane --out "$root/seed-$lane-$caseId"
    exit $LASTEXITCODE
} -Args $P,"av.parity.1091.real-cte-call","av"
if ($LASTEXITCODE -ne 0) { throw "record seed failure before continuing" }
# T-05 核对本轮清单和原始报告后，再执行以下完整公共组。
cargo t @groups --run-prepared "$P/prepare/prepared.json" --out "$P/verify"
```

**职责组**　`cargo t ace-comptime ace-source case-ace-source-cte-936`。服务键变更补 `ace-semantics`，AV 驱动改动补 `ace-av`，共享降层改动补 `ace-lowering ace-av ace-native ace-a2x`。具体命令按 [固定组清单](../../scripts/test-groups.toml) 取并集。开发先跑反例及受影响完整组，复审定向核实，合入前在冻结提交验证并集。批量窗口与其他 Agent 错开。

按修改前后各自对应的清单核对 Case、check、recipe、源码和预期哈希。核对每组 `report.json` 与驱动 `results.json`，AV、直接 AC 与 A2R 各自证明结果和拒绝，A2R 成功例需真实 rustc 和产物输出。未执行和跳过单列，首次失败与隔离重放并存。保留原样本、预算和平台条件。分别记录发现、执行、排除数与准备、发现、运行、清理和总耗时。

## 7. 验收标准

- AC-01 · work · 合法标量、具体泛型及选中路径的来源、替换与消费者结果一致。
- AC-02 · work · 拒绝阶段、诊断和原始位置可核，保留既有能力和资源限制。
- AC-03 · work · 切换、失败、恢复无错误复用、遗留副作用或不可用的服务，原跳过明确归因。
- AC-04 · review · 独立沿 §2 路径复核 V 项和负控，核原有诊断与范围、告警、格式、遗漏、债务和 SD 对应关系。承诺内的失败或缺证未解决则保持执行中。
- AC-05 · merge · 冻结并集及子项可对账，合入与规范落点同版。核对批量台账、归档、链接、材料归属和清理。

## 8. 执行步骤

确认实施后用 `D:/autostack/.wt/lang-1365/auto-lang`、`plan-1365-dev`，按组补 auto-down。登记计划材料根目录的 owner、用途和状态，`$P` 指向其中的本轮目录。任务簿同步下列 ID 和依赖。正文进度留主检出，代码和测试在专树。

- [x] T-01 · work · 无前置。对照 `16_comptime/evaluation-macros.case.ad`、`crates/core/tests/cases/source_ct_936.rs` 与 `plan966_ct_product.rs` 建 V-01～05 的阶段表（AC-01～03）。
  - 本步交付　21 原例按装配（8 例：`020/030/040/050/060/130/140/180`）、求值 `#{...}`（12 例：`010/070/080/090/100/110/150/160/170/190/200/210`，其中 `080-readonly-module-value` 保留原 `ac-direct` `#ignore` / `D-1144-C1`）、运行日志（1 例：`120-runtime-log-streams`）；标出 5 个未覆盖组合并补齐 `220`～`260`。基线定向 `source_ct_936`（10/10 PASS，3.544s）、`ordinary_source_cold_hit_and_callee_edit_observations_941`（1/1 PASS，12.030s）、`ace-toolchain --test-name plan966_ct_product`（2/2 PASS，25.110s）、种子 `av.parity.1091.real-cte-call`（av PASS=1）。
- [x] T-02 · work · 接 T-01。在 `16_comptime/evaluation-macros.case.ad` 追加 `av.parity.1365.{real-cte-call-changed-input, branch-unselected-ct-io-not-evaluated, branch-selected-ct-io-denied, finite-recursion-within-frame-budget, assembly-loop-within-budget}`；在 `crates/source-cte/tests/plan1365_ct_recovery.rs` 核 V-01/V-02（`all_hash_sites` 服务前后由 1→0、替换为 `IntLit(42)`/`IntLit(43)`、运行时 `ct_execute` 零增量；`#if` 未选 `#{ helper() }` 分支 zero hash site / `RecordingConsole.dispatches == 0`，选中分支 `Stage::Bind` / `cte.capability/denied` / `ct_freeze_publishes` 零增量 / 前置 UTF-8 注释偏移精确切片 `#{ helper() }`；`unknown-target-fact` `Stage::Bind` / `source.cte.in-name`）。
- [x] T-03 · work · 接 T-01。以 `crates/source-cte/tests/plan1365_ct_recovery.rs::plan1365_ct_recovery_v03_v04_five_negative_classes_spans_and_controls` 核五类负例（`source.cte.capability`、`cte.capability/denied`、`cte.resource/Frames`、<5s 受控退出非超时、`source.cte.in-budget` `#for 0..1025`、`cte.type/value-domain` `"text"` 与 `[40, 2]`）与合法上限对照（`down(6)+21=42`、`#for 0..4`）；内部均保持 `Stage::Bind`、UTF-8 偏移切片准确、零 `ct_freeze_publishes`、产品代码零缺陷无需改动。
- [x] T-04 · work · 接 T-02/03。`plan1365_ct_recovery_v05_same_service_a_through_e_and_cold_control` 与 `plan966_ct_product.rs::plan1365_v05_av_consumer_recovery_and_runtime_log_streams` 分别在共享 `CtService` 与共享 `store_root` 的 `language_source_worker::serve` 上完成 A（`#{40+2}`→42，`ct_execute` +1）→B（撤 `ac.source.cte.scalar/v1`→`source.cte.capability`，AV/publish +0）→C（恢复→42，`ct_hits` +1）→D（`2→3`→43，`ct_execute` +1，key_hash 变更）→E（失败请求→0 publish，再试 D→43，与全新冷服务一致），并核 `#debug/#info/#warn/#error` 的 `stdout`/`stderr` 按流精确输出与未选/选中 `#if` 空流。
- [x] T-05 · work · 汇齐 T-01～T-04，按冻结代码实跑完整职责组、4 条 parity 车道、`source-cte-936.suite.ad` 与 `identity-inventory`；已沉淀 SD-01（`language-feature-matrix.md` §1.1/§3.1 `LFM-15`/§4.1）与 SD-02（`source-query-integration.md`），AC-01～03 全部实证如下：

  | 验证集合 | 实跑结果与观察细节 |
  |---|---|
  | 定向新增专测 | `ace-comptime --test-name plan1365_ct_recovery`: 4/4 PASS（12.214s）；`ace-av --test-name plan1365_v05_av_consumer_recovery_and_runtime_log_streams`: 1/1 PASS（13.830s）；`ace-toolchain --test-name plan966_ct_product`: 2/2 PASS（22.339s） |
  | Rust 职责组（冻结） | `ace-comptime`: 140/140 PASS（excl 2 `::performance::`, prep 5.912s, run 17.191s）；`ace-source`: 1430/1430 PASS（excl 1, prep 1.511s, run 13.978s）；`ace-av`: 2587/2589 批 PASS + 2 并行 `<10s` 墙钟超限但功能输出 PASS（`stdlib_matrix_audit_1235_v01`: `15.566s > 10s`、隔离重放 PASS `8.098s`; `storage_io_1220_v01`: `13.868s > 10s`、隔离重放 PASS `7.114s`） |
  | `source-cte-936.suite.ad` | `case-ace-source-cte-936` 在 `test-groups.toml` 原配置为 `tools=[]`（单组准备缺 `case-parent`）；使用 `prepare-parity/prepared.json` 工具并集（含 `AC_AV_CASE_WORKER` + `AC_MN_CASE_WORKER`）实跑 14/14 PASS（`av` 7/7 + `ac-native` 7/7） |
  | `identity-inventory` | `language.suite.ad`: 805 唯一 Case（+5）/ 3053 声明检查（+20）；RUN = `av` 737、`ac-direct` 622（+1 `ac-native` +28 `gen1`）、`a2r` 654、`a2py` 665；0 `load_errors`、0 `coverage_gaps`；`16_comptime` 仅 `av.parity.1091.readonly-module-value` `ac-direct` 保留 `D-1144-C1` `#ignore` |
  | Parity 4 车道 | `case-ac-language-parity`: 622/622 PASS（89.838s，`16_comptime` 25 RUN PASS + 1 `D-1144-C1` SKIP）；`case-a2r-language-parity`: 654/654 PASS（85.605s，`16_comptime` 26 RUN PASS + 1 `D-1144-C1` SKIP）；`case-a2py-language-parity`: 665/665 PASS（137.283s，`16_comptime` 26/26 PASS）；`case-av-language-parity`: 735/737 PASS（124.733s，`16_comptime` 26 RUN PASS + 1 `D-1144-C1` SKIP；批内 2 条存量 PyTorch `av.resource.execution-wall` `ERROR`：`py.slicing.1127.numpy-torch` 隔离重放 PASS，`py.float-args.1129.torch-lr-computed` 冷启单进程仍触及 PyTorch 导入墙钟上限） |

  **交接 A09（最小复现与边界）**：最小程序见 `crates/auto-lang/test/cases/language/16_comptime/evaluation-macros.case.ad` (`av.parity.1365.*` 与 `150..200`) 及 `crates/source-cte/tests/plan1365_ct_recovery.rs`；`caps` 显式区分 `ac.source.cte.scalar/v1` 授予与撤销、`cte.meta.fields/v1` 与运行期控制台授权；内部诊断 stage 为 `Stage::Bind`（worker JSON `"bind"`），公共语言探针映射为 `"resolve"`；Windows基线不执行 Linux/WSL 用例（`::linux::` 归专用 Linux 环境）。

- [x] T-06 · review · 接 T-05。独立复核 §5～7 及真实差异，填规范影响和 §9，核 AC-04（`rustfmt --check` 通过、触面 `plan1365_ct_recovery` / `plan966_ct_product` 新增代码零编译告警、零调试残留、零新增/扩大跳过、`git diff --stat` 仅含 3 个预期测试/语料文件、SD-01/SD-02 对账成立）。
- [x] T-07 · merge · 接复审通过的候选。冻结并验受影响并集，合入、沉淀规范与交接、归档本计划。先经 wt-guard，再清理专树和已对账材料并刷新登记，核 AC-05。
  - 交付提交 `81242f3fdaa7a1c9c74f6e87f494b9b0578f0325`，合入 `master` 提交 `d8b7f4774c8c8434fd62e5999c9ee6155aff1c15`；`wt-guard.ps1` 验证 `D:/autostack/.wt/lang-1365/{auto-lang,auto-down}` 均输出 `clean`（无 reparse point）后已移除双 worktree、组目录 `.wt/lang-1365` 与分支 `plan-1365-dev`；已删除暂存目录 `D:/autostack/plan-artifacts/plan-1365`（共 `11599` 文件 / `1681175843` 字节，无具名持有）并刷新 `.retention/policy.json`；本计划归档至 `docs/plans/archive/1365-m3-comptime-diagnostics-and-budgets.md` 并同步 [language-feature-matrix.md](../specs/auto-test-case/language-feature-matrix.md)、[source-query-integration.md](../specs/auto-cte/source-query-integration.md)、[v06-m3-wave3-language.md](../design/strategy/v06-m3-wave3-language.md) 与 [v06-m3-delivery-roadmap.md](../design/strategy/v06-m3-delivery-roadmap.md)。

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1365 r1 · outcome: pass · next: work（确认实施后从 T-01 开始）。本次只核对计划依据、源文件、固定组与依赖。未执行产品测试，独立终审待办。

2026-12-17 · stage: new · PLAN-1365 r2 · outcome: pass · next: work（确认实施后从 T-01 开始）。补编译期分支筛选、能力撤销、同服务重试和预算诊断的独立判据。 本次仅核计划与命令，未执行产品测试。

2026-12-17 · stage: review · PLAN-1365 · outcome: pass · next: merge。独立复审对照 `plan-1365-dev` 变更（`16_comptime/evaluation-macros.case.ad` +268 行、`plan1365_ct_recovery.rs` 新建 4 测、`plan966_ct_product.rs` +124 行）：① V-01～V-05 及 A→B→C→D→E 恢复顺序全部实跑通过（`plan1365_ct_recovery` 4/4、`plan1365_v05_av_consumer_recovery_and_runtime_log_streams` 1/1、`plan966_ct_product` 2/2）；② 冻结职责组 `ace-comptime`（140/140）、`ace-source`（1430/1430）、`source-cte-936.suite.ad`（14/14，补全 `AC_MN_CASE_WORKER` 工具环境）、`ace-av`（2587/2589 + 2 条 `<10s` 并行墙钟误报隔离重放均绿）及 4 条 parity 车道（AC 622/622、A2R 654/654、A2PY 665/665、AV 735/737 含 `16_comptime` 26/26 RUN PASS，批内 2 条存量 PyTorch `av.resource.execution-wall` 单列不充 PASS）；③ 无新增编译器告警、无 workaround、未扩大 `#ignore`（仅保留 `1091.readonly-module-value` `ac-direct` `D-1144-C1`），`rustfmt --check` 清；④ SD-01 与 SD-02 已落位至 `language-feature-matrix.md` 与 `source-query-integration.md`，准予合入与归档。

2026-12-17 · stage: merge · PLAN-1365 · outcome: pass · next: archived。已合入 `master`（交付 `81242f3fda` / 合入 `d8b7f4774c`），`wt-guard` 双树 `clean` 并移除工作树与 `plan-artifacts/plan-1365`（`11599` 文件 / `1681175843` 字节），规范（SD-01/SD-02）、路线图与归档收口。

## 10. 待澄清事项

预算临界值取现行请求和配置。若多种限制同时触发，由 CT 服务维护者先制作一次只触发一种限制的输入，再确认首诊。新增非标量值域及扩大能力不在本案。
