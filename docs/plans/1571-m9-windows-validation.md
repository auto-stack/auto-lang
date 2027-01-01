---
plan_id: PLAN-1571
status: drafting
feature_name: m9-windows-validation
author: [Codex]
created_at: 2027-01-01
updated_at: 2027-01-02
plan_revision: 1
priority: P1
milestone: v0.6-M9
depends_on: [PLAN-1570]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: []
current_step: 0
total_steps: 4
---

# [PLAN-1571] M9 · M9-W Windows 服务、FFI 与实例验收

## 0. 变更摘要

用 1570 冻结的 M9 源码和实例，在原生 Windows x64 验证已选实现、服务派发、Win64 回调和适用后端。交 1573 一份可复验的 Windows 结果。

## 1. 目标

同一调用在服务内外得到正确的值和归属。类型、权限、代次或线程错误应在对应边界拒绝，不产生违规调用，恢复有效输入后可再次使用。

## 2. 架构方案

共用 1570 的实例、变体和独立预期，在本机重建 MSVC 工具与 SDK。将实际受检产物送入服务和下游，另以原有宿主测试核许可、原生线程和清理。

## 3. 技术栈

原生 Windows AMD64、PowerShell 7、MSVC、Rust、Python 3、AACE CLI、AAV、PE/COFF、Win64 DLL。

## 4. 需求分析与背景调查

依据 [Design 86 §2.2](../design/86-v06-typed-instances-and-task-lifetimes.md#m9-final)、[最终批路线](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-final)和[模块总览](../specs/overview.md)。

- [M9-W 分工](../design/strategy/v06-m4-m13-platforms.md#m9)及[交接指南 §9](../guides/m35-spark-execution.md)要求目标实测。[Windows 手册](../guides/m85-windows-intake-and-runbook.md)的工具制备和 C-01、02、06 提供入口，M8.5 的收据未覆盖 M9。
- [AAC 服务](../specs/auto-ac/aac-service-boundary.md)与[回调规范](../specs/auto-abi/resource-and-callback-bridge.md)规定了既有边界。另核 [M6 服务](../../crates/auto-lang-ace-host/tests/m6_inprocess_service.rs#L200)的代次、许可和持有计量及 [1309](../../crates/abi/tests/cases/ffi_3a_general_callback_1309.rs#L538) 的真实工作线程。

## 5. 详细设计

1. 取 1570 归档中的各仓完整提交、锁、样本和适用后端，核 Windows 工具、运行库与依赖来源。目标专属二进制分列摘要。输入以原始字节核对，避免检出换行改动导致区间漂移。
2. 为本机服务和 DLL 补定向调用，核源码实例、受检载荷、实际调用、返回及回收。原宿主测试单列，不能替代实例接入。按适用面分列 AAV、原生、AA2R 和生成 Rust 执行，保留已知排除项。Windows 排除 Linux 目标及 WSL。
3. 只改验收入口。共同问题带首败、调用链和复现输入交生产方，改版后与 1572 同步，按受影响范围重验。不得以局部补丁或旧版绿单签收。

### 规范增量

无。本案验证已交付合同，站端实测和限制写入 §9 及最终批路线。

## 6. 测试设计

均未执行。T-01 在本案专树配置 `$P`、`$WinSdk`、`$Cli` 并按手册 §2 制备，T-02 建下列 Windows 入口。逐令核退出和实际执行数。

```powershell
cargo build --offline --locked -p auto-lang-ace-host --example m8-aace-cli
python -B scripts/m8_sdk_package.py --target x86_64-pc-windows-msvc --validate-sdk $WinSdk
cargo test --offline --locked -p auto-lang-ace-host --test m6_inprocess_service -- --test-threads=1
cargo test --offline --locked -p ace-abi --test conformance -- --test-threads=1 ffi_3a_general_callback_1309 win64
python -B tests/m9/product/1571/replay.py --cli $Cli --sdk $WinSdk --out "$P/m9-w"
```

| 项 | 输入与判据 | 验收 |
|---|---|---|
| V-01 | 冷建、重开同一工程，默认 RACE 不探 SDK，显式 `--ace-impl=auto` 不调用 RACE 或 `project.rs`。核 PE32+ AMD64 `0x8664` 和实际加载 DLL。1570 V-06 选择 Windows 分支得 42，重复当前分支原位拒绝。错目标或混用缓存时不得沿用成功。 | AC-01 |
| V-02 | 按 1570 交接逐例验。含 1569 的 440/450、1364 体编辑与恢复、460 AAV 得 42 和 470 原位拒绝。合法实例实际通过服务调用，错类型、旧代次、撤权或错误实参在对应阶段拒绝，核原文范围、无违规派发、无新成功产物。 | AC-02 |
| V-03 | 动态文本跨线程只消费一次，活动借用及亲和冲突不得到达 DLL。另核 1309 中无许可拒绝、获准 `CreateThread` 回调得 63、撤销旧租约及新租约独立。服务双实例隔离，最后持有释放后 `live_instances`、`live_owned_bytes` 为零，故障恢复后重开合法例。 | AC-02 |

## 7. 验收标准

- AC-01 work · V-01 能定位同版本机工具、真实加载件及实际选择，混版可识别。
- AC-02 work · V-02/03 逐例记录运行值、诊断、调用和释放。未跑、过滤和环境失败单列。
- AC-03 review · 独立核对冻结输入和 Windows 实际子项，复查负控有效、恢复及首败归因。
- AC-04 merge · 冻结验证通过后合回，交 1573 可重建命令和实测摘要，归档并守卫清理。

## 8. 执行步骤

确认后同步 Spark 已合入的 1570，在 Windows 建 `D:/autostack/.wt/lang-1571/auto-lang`、`plan-1571-dev`，登记 `$P = 'D:/autostack/plan-artifacts/plan-1571'`。与 1572 独立并行，各自复审后在 Spark 顺次合回 `master`。M10 新提交不替换本案产品基面。

- [ ] T-01 work · 接 1570。核 §10、工具链与交接，执行 §6 制备和 V-01，AC-01。
- [ ] T-02 work · 接 T-01。补 `tests/m9/product/1571/replay.py` 及必要的同目录消费者，执行 §6 全部，AC-01/02。
- [ ] T-03 review · 接 T-02。停写独审 Windows 结果与重放，AC-03。
- [ ] T-04 merge · 接 T-03 通过。核实合入差异、折叠 §9 和清理站端输出，AC-04。

## 9. 复审记录

2027-01-01 · `stage: new` · PLAN-1571 r1 · `outcome: pass`（仅草案编制）。设计基面 `abb849267f`，Spark 取号 `4d4b73c38c`。已获规划授权，尚未实施或验收。`next: work` 须确认本案范围并核实前置交付。

2027-01-02 · 用户确认 M9 收官与 M10 分案，PLAN-1571 r1 按 `9fcbd43757` 的 §5～8 实施。`next: work` 待 1570 合入并核实交件。当前未开工。

## 10. 待澄清事项

Windows 负责人在 T-01 核实本机环境及受检实例实际接入服务、外调的路径。缺机器、工具或必验路径时标待验，明确恢复条件，不能用 Spark 结果代签。
