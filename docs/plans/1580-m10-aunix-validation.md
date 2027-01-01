---
plan_id: PLAN-1580
status: drafting
feature_name: m10-aunix-validation
author: [Codex]
created_at: 2027-01-01
updated_at: 2027-01-02
plan_revision: 1
priority: P1
milestone: v0.6-M10
depends_on: [PLAN-1578]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: []
current_step: 0
total_steps: 5
---

# [PLAN-1580] M10 · M10-A Aunix 生成程序、SysV AMD64 和恢复

## 0. 变更摘要

在 Spark 用 [1578](1578-m10-target-cache.md) 的产品候选制备 GNU AMD64 输入，在实际 VMware Aunix x64 运行生成物。以真实布局、链接库和失败恢复验证跨目标缓存，交 1581。只改验收入口。

## 1. 目标

同源、同编译目标下，干净构建和复用后生成的 ELF 在来宾上行为一致。证明目标事实来自声明的目标、程序调用期望的库、拒绝请求无新成功件。记录编译期实际执行位置，分开判断制备、目标运行和主机授权。

## 2. 架构方案

在 Spark 建立 AAPCS64 → SysV AMD64 → AAPCS64 的冷暖对照，打包同源 AMD64 变体、独立期望和探针。来宾按包外清单核对后离线实跑，对照手写函数和本目标 C 探针。验证程序放在本案专树，来宾只留受控副本，无需在来宾构建编译器。

## 3. 技术栈

Spark Linux ARM64、AAC、AAV、GNU x86_64 交叉工具、ELF、SysV AMD64、Python 3、VMware Aunix。

## 4. 需求分析与背景调查

- [模块总览](../specs/overview.md)、[增量驱动](../specs/auto-ac/aac-incremental-driver.md)、[Linux 原生合同](../specs/auto-ac/linux-native-platform.md)、[Design 88 `5～6](../design/88-v06-amp-comptime-and-generation.md#m10)、[分案](../design/strategy/v06-m9-m13-delivery-roadmap.md#m10)与[平台表](../design/strategy/v06-m4-m13-platforms.md#m10)共同定义本案输入和判据。
- [Linux 编译期执行域](../../aac/host/cte-entry/ct_domains_lnx.at)现有 ARM64 常量。[gen-next](../../tests/aac-gen1/src/bin/gen-next.rs#L398)未列 GNU AMD64。[SDK 校验](../../scripts/m8_sdk_package.py)支持该三元组不能证明目标正确。核 1572、1578 实际交付的降层入口及目标来源。
- 参照[跨站指南 §9.2、§10](../guides/m35-spark-execution.md)、[来宾手册 §4](../guides/m85-windows-intake-and-runbook.md)、[制备工具](../../scripts/aunix_cross.py)和[传输工具](../../scripts/aunix_transfer.py)。只沿用制备、收件与实跑方法，不依赖旧包或 1579 的临时件。

## 5. 详细设计

1. 固定源码、各仓版本、样本、SDK、执行器、目标资料、链接器、目标库与独立预期。先贯通一个 42 的 x64 ELF 并实跑。只记录实际支持的路径，缺少必要能力回生产方，保持待验。
2. 为相同结构生成布局查询和 C 探针。真实读取大小、对齐和偏移，用同名不同标记的库区分选择，核动态加载器、实载路径和调用结果。静态件按其合同另验。禁止以同为 64 位或 OS 分支相同推定 ABI 相同。
3. 分空缓存与保留缓存，改变目标、增删字段、移动调用、撤权再恢复。负控在编译端观察当前诊断和发布，来宾验证已准入程序及错件拒绝。计数按发生端记录，不把来宾运行视作编译器在来宾执行。
4. 包外固定文件摘要、目标标识、入口和预期。先核快照、系统代际、解释器、路径、权限及完整性，再在空目录验收。移走开发树依赖，换目录复跑。禁止以模拟、交叉编译成功或 Windows 结果代签。

### 规范增量

无。验证 1578 的既有合同。实测和不适用项写入 §9，合入时更新 M10 分站进度。

## 6. 测试设计

T-01 按指南 §10 配置同源 CLI、已验目标 SDK、GNU 工具链和独立绝对路径。下述 `prepare.py`、`replay.py`、`layout.c` 为 T-02 新增。来宾侧 `BUNDLE`、`ELF`、`GENERATION`、`PYTHON` 由包外核准。每次使用新输出根。

~~~bash
# Spark
set -euo pipefail
python3 -B scripts/m8_sdk_package.py --target x86_64-unknown-linux-gnu --validate-sdk "$SDK"
python3 -B tests/m10/product/1580/prepare.py --self-test
python3 -B tests/m10/product/1580/prepare.py --cli "$CLI" --sdk "$SDK" --out "$P/bundle"
# VMware Aunix，按指南 §10.3 在执行前核全部文件和外部摘要
set -euo pipefail
test "$(uname -sm)" = "Linux x86_64"
test "$(readlink -f /run/current-system)" = "$GENERATION"
readelf -hW -lW -dW -VW "$ELF"
"$PYTHON" -B "$BUNDLE/replay.py" --bundle "$BUNDLE" --out "$GUEST_P/m10-a"
~~~

| 项 | 实验及独立判据 | 验收 |
|---|---|---|
| V-01 | 核每件 ELF64、EM_X86_64、解释器与符号版本，记录来宾系统、实际库与摘要。错版、ARM64 件和替换库在执行前拒绝，不能用另一份程序补跑。 | AC-01 |
| V-02 | ABI 读取值和 SysV 专用调用标记匹配独立 C 探针。纯算术仍为 42。核 1578 目标轮换、已读依赖、重算原因和选用符号。 | AC-02 |
| V-03 | 初始、添加公开字段、恢复。来宾执行冷建与复用所得程序，手写与生成均为 42、43、42。记录返回值、输出和进程退出。调换加载目录后不依赖 Spark 路径。 | AC-02 |
| V-04 | 编译端先热命中再撤权，另做非法借用、缺字段和错目标页，核正确拒绝或重算、当前原文、无越权外调及无错误发布。合法恢复重开，再取新输出到来宾执行。 | AC-03 |

自动反控含包装和清理每例 ≤10 秒，制备、跨站传输与来宾集成单列。逐项记列出、实际执行、首败、重放和条件排除。包装成功而未执行目标程序仍待验。

## 7. 验收标准

- AC-01 work · V-01 证明实际来宾、程序与目标库身份，错件受控拒绝。
- AC-02 work · V-02/03 布局、选库、结果、重开与手写对照一致。
- AC-03 work · V-04 失败后无错误发布，合法恢复件可运行。
- AC-04 review · 独立按提交核查两端实测、调用次数、过滤项及恢复。缺口带最小输入回生产方。
- AC-05 merge · 同版本验证并集通过，交 1581，记录全部输出、清理和归档。

## 8. 执行步骤

确认且 1578 合入后，在 Spark 从已验主线建 `~/autostack/.wt/lang-1580/auto-lang` 和 `plan-1580-dev`，独立于 1579。登记 `P=$HOME/autostack/plan-artifacts/plan-1580` 及来宾同属本案的绝对副本根 `GUEST_P`、用途和状态。禁止链接，来宾无第二实施树。

- [ ] T-01 work · 核 §10，按指南 §10 和 §6 的 SDK 校验、来宾身份和 ELF 检查贯通单例，核 V-01。
- [ ] T-02 work · 在 `tests/m10/product/1580/` 新增 `prepare.py`、`layout.c`、库对照和 `replay.py`，执行 §6 Spark 段和错件反控。
- [ ] T-03 work · 核外部清单，按 §6 来宾段执行 V-01～04，换目录及恢复各用新根，核 AC-01～03。
- [ ] T-04 review · 冻结提交，独立复核 V-01～04 实跑、首败和重放，核 AC-04。
- [ ] T-05 merge · 核合入差异与受影响验证。按 `covered_commit` 对账 1580 整十批次，由主检出单实例负责。合回、折叠 §9、更新路线、归档并核两端清理及守卫，核 AC-05。

## 9. 复审记录

2027-01-01 · `stage: new` · PLAN-1580 r1 · `outcome: pass` 仅草案编制。`next: work` 待确认且 1578 合入。未执行、未复审、未签收。

2027-01-02 · 用户确认 M9 收官与 M10 分案，PLAN-1580 r1 按 `9fcbd43757` 的 §5～8 实施。`next: work` 待 1578 合入并核实交件。当前未开工。

## 10. 待澄清事项

T-01 由 Spark 与 Aunix 负责人核准 GNU AMD64 降层路径、快照和工具身份。1572 的已验入口只作参考，以新候选贯通单例后关闭。缺项不提前签收。
