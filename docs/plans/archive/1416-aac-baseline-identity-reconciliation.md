---
plan_id: PLAN-1416
status: archived
feature_name: AAC 1044 基线身份核准与 Windows 复验
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac, auto-test-case]
current_step: 5
total_steps: 5
---

# PLAN-1416 · AAC 1044 基线身份核准与 Windows 复验

## 0. 变更摘要

用户要求先另案修复 [D-1399-01](../KNOWN-DEBT-AND-RISKS.md)，旧组 43 项全部通过后再修 D-1385-01。允许低并发，超时等空闲复验。

## 1. 目标

按 1044 既有合同恢复真实输入身份，复核六个首败和整组负控，回交 [1399](../1399-m35-windows-language-aac-acceptance.md) 与 [1401](archive/1401-m35-windows-milestone-signoff.md)。

## 2. 架构方案

维持现有 11 行、唯一载体和匹配语义。核准源内容与职责迁移后更新过期的五个 SHA-256 前 16 位。保留历史收据和权限边界。

## 3. 技术栈

Windows x64 MSVC，PowerShell、Rust、cargo t、nextest。D:/autostack/.wt/lang-1405/auto-lang，plan-1405-dev，材料仅 D:/autostack/plan-artifacts/plan-1405/auto-lang/r01。

## 4. 需求分析与背景调查

参见[总览](../../specs/overview.md)、[1044 合同](../../specs/auto-ac/aac-baseline-and-subject.md)、[身份规则](../../specs/auto-test-case/ace-m2-stage-verification.md)、[设计 59](../../design/59-aac-native-bootstrap-and-compiler-subject.md)、[AAC 路线](../../design/strategy/aac-delivery-roadmap.md)、[W1](../../design/strategy/v06-m35-delivery-roadmap.md#w1) 和 [1415 验证](../archive/1415-aac-windows-grammar-and-contract-parity.md)。基面 7e5412052c。6be234d5c0 和 bcaa0f2661 都有 37/43，v01～06 均先报 design59 失配，实际模块已迁至 auto-test-cases。对 63068839be 的历史基准复核全部 11 个输入。

## 5. 详细设计

核两份文档的 Spark 分工调整、SourceProfile 与 HIR 的导出和基础语法与 overlay 的关系。只修改 crates/auto-lang/test/cases/ace-m2/aac-baseline-1044/contract-profile.tsv 中 design59、roadmap、source-mod、source-hir、grammar 的摘要及来源说明。维持 M2-A 的 6217 字节前缀、其余身份、预算、供给与所有测试原义务。核 crates/auto-test-cases/src/aac_baseline.rs。同步 W1、W4 及路线的状态。

### 规范增量

无合同变化。既有规范要求正式输入核准后同步更新。历史快照不动。

## 6. 测试设计

V-01 核 63068839be、工作基面、修复版身份及历史 43 键。V-02 核 985 收据、其他行和每项原路径，错摘要仍拒绝。V-03 在修复提交 cargo t --list，cargo t auto-test-cases --select-only、--prepare-only --debug-tools、--run-prepared。核发现与终态、子校验、原六项和两个模块各九项。共享 AAC 实际生产源码与 1415 未变时复用其 8 个 profile、Boot、目录、语言组与增量证据。排除 Linux/WSL 与正式性能。V-04 合入后核身份、回交与清理。拟执行，实测记 §9。

## 7. 验收标准

AC-01 work · V-01、02。原合同完整，仅核准五行。AC-02 work · V-03。原 43/43，无漏项。AC-03 review · 独立复审变更、负控、告警和规范。AC-04 merge · V-04。合入同版、归档、清理，交 W1 和 W4。

## 8. 执行步骤

- [x] T-01 work · 核身份、变更与初始失败。V-01，AC-01。
- [x] T-02 work · 接 T-01，更新五条身份并保留原约束。V-02，AC-01。
- [x] T-03 work · 接 T-02，复验 auto-test-cases。V-03，AC-02。
- [x] T-04 review · 接 T-03，独立核实上述原件。AC-03。
- [x] T-05 merge · 接 T-04，合入并交验收线，清理。V-04，AC-04。

## 9. 复审记录

2026-12-20 · stage: new · r1 · outcome: pass · next: work。用户已确认另立修复、43 项复验和后续顺序。

T-01 · 基面 `7e5412052c43b0b93074545a2c2dd85d4bcde834`，专树 `ff90426199a063bfc0dadc96959afb9d4e48e53a`，同组 auto-down 48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9。旧 1399/r02/pin-audit 与 1400/r04/pins-run 的 43 键相同，六个 v01～v06 都先报 profile.identity.design59。独立核准由 aac_windows 只读对照 63068839be 至 bcaa0f2661。47dd36408f、79c2b3f70d 调整归档链接和 Spark 覆盖，Windows 原生责任不动。7f417b06d8 的导出转至 ace-source-ast，18 个常量、SourceProfile、HirDomain 的行为保留，ObjectKey 两方法仅可见性扩展。profile.rs / ast.rs 原字节摘要前缀 B02FF62538A3F167 / 3B019E26E4C23365。a9f2dd391a 拆基础语法与 overlay，bcaa0f2661 纠正分派。auto-file-mode.at / auto-config.at 的摘要为 256F3241B0EE15F8 / 29D5DFB6897E39E9。1415 的独立生产对照已验八种嵌入资料、28 种生产配置、启动、目录、193 项语义和实际消费者。对照 bcaa0f2661，至本案仅文档与五行 TSV 变化，编译器、输入和这些用例未变。该复用不代替 V-03。

T-02 · `python -I -B "$P/audit.py"` 0.793058s，exit 0。对每个 path:sha16 读真实原字节，核 63068839be 全部 11 条及 6be234d5c0、专树各五个差异。985 前 6217 字节 SHA-256 为 `045340642830E6B0941B7B743B7410F3E61680CC6901661F10BBD7593E767665`。只替换下表五个摘要与说明，逐行核对，修复后 11/11。TSV SHA-256 由 `82524556215625d5c745788c8a9b13e2f86b72eb3b11a18d17fb79785ae5f3f5` 变为 `adcf6bb81c8294ffb77f00ebe3db9b1478b5a82ecd078c57c65d41b8739ec27b`。未替换基础规则路径或新增 overlay 身份。

| 身份 | 原值 | 新值 |
|---|---|---|
| design59 | 9C1280042AD15C33 | A85FF540C46BF13E |
| roadmap | F239FEA5BC83192E | 702CDC68452CC9B1 |
| source-mod | E330ABDF3C36E8BA | A1CD2F97B0339B95 |
| source-hir | 3BDDB1926F052063 | AC1EF518DA89A610 |
| grammar | 90596E57B4DD2567 | F5D5B424D6FB9820 |

实施提交 `3167f093cf38e256a21b810cac1ef66b67b7927f`。本机其他仓有构建，按用户授权不等待，编译最多 2 路、测试串行、低优先级。cargo t --list 0.9485516s，--select-only 0.2220038s，均 exit 0。

T-03 · 在 `3167f093cf38e256a21b810cac1ef66b67b7927f` 用 cargo t auto-test-cases --prepare-only --debug-tools --out "$P/pins-pre"，再 --run-prepared "$P/pins-pre/prepared.json" --out "$P/pins-run"。准备 207.8431606s，运行命令 7.2874485s，驱动 6.5688s（发现 0.38855s、执行 6.14947s，子清理含在内），均 exit 0。Windows 组内 43/43，组外 136 未选，原条件忽略 0，实测单线程。原始终态、发现、两次旧版与本版的 43 个唯一键完全相同。核对脚本首次拼接转义错误，在解析期即停止；修正后原件对账 0.003147s。aac_baseline 9/9、obligation_ledger 9/9，v01～06 分别 0.0239255、0.0238792、0.0233226、0.0226501、0.036882、0.023348s。无新增用例或超时。child_validation.valid、gate_passed 为真，not_run 和 errors 为空。逐行排序键加 LF SHA-256 `ba607d734506086ffb69b8dd288d7dde1f3ccd30b64a3c39fa0a3ee2082bfdb0`，prepared.json 为 `5ac711e4417ab2ab1ea80dc667840557498536d2566a4e632cf704a3db35032a`，results.json 为 `4344f5e874f693e79a4394a14c8b9a71be8b1be1ffe8b7776e7e0135a4351b57`。

**stage: work · r1 · outcome: pass · next: review**。AC-01、02 完成。git diff --check 通过。仅 TSV 文件有变化，存量编译告警交独立复审。

**T-04 · stage: review · review_scope: final · outcome: pass · next: merge**。独立只读复审 dll_audit 绑定 r1 和 3167f093cf，AC-01～03 已验。五版收据前缀一致，旧版两组失败完全相同。三轮发现、选择与结果逐项核对；24 条原编译警告逐项相同，没有新增。详见[正式复审](../../reviews/plan-1416.md)。

**T-05 · stage: merge · landed / canonical_verified**。本地 master 从 ff90426199 快进到 3167f093cf，树 ab307c05d8dc10e1fbdebb1bdd5b727f5f99f9c0。TSV 摘要与实施版完全一致。冻结提交未变化，复用 V-03。无规范增量。D-1399-01 关闭，W1 及 W4 的增量 06 修订交接已记入各案，四条修订行均通过，材料摘要 9922723a5bd5f42bef82b0a964621aa78471db56a828d289ad47c9655088c187。见[交付报告](../../reports/plan-1416.md)。外置材料只在本案 r01。构建只在本树 target 和 scripts/full-regression-driver/target，无其他外置消费路径。旧版首败仍在各自计划。

**2026-12-20 · cleaned · outcome: pass · archived**。归档 b867621bdd。核路径、归属、活动进程及所有输出根。双树与材料均经 wt-guard.ps1 clean，移除两树、合入分支及空组，随树清理两处 target 6,644 文件、2,369,269,999 逻辑字节。删除唯一材料区 30 文件、9,854,670 逻辑字节，复核路径均已不存在，关闭登记，无保留。

## 10. 待澄清事项

无。范围外的失败按责任单列。
