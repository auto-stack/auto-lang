---
plan_id: PLAN-1417
status: executing
feature_name: Win64 COFF 未初始化节的 A09 恢复
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-ac/linux-native-platform.md]
new_spec_components: []
touched_goals: [ac-native-target-identity]
affects: [auto-ac, auto-av]
current_step: 0
total_steps: 6
---

# PLAN-1417 · Win64 COFF 未初始化节的 A09 恢复

## 0. 变更摘要

用户要求先修 D-1399-01 并复验原 43 项，通过后修复 [D-1385-01](KNOWN-DEBT-AND-RISKS.md) 并继续 M3 Windows 验收。前置已由 [1416](archive/1416-aac-baseline-identity-reconciliation.md) 完成。

## 1. 目标

让实际 Windows AMD64 可重定位 COFF 的纯未初始化节能从 A09 恢复，保留所有真实文件窗口及重定位、符号、字符串表的结构检查。交回 [W2](1400-m35-windows-native-abi-acceptance.md) 和 [W4](1401-m35-windows-milestone-signoff.md)。

## 2. 架构方案

在共享格式检查器中区分无文件数据和实际声明的文件窗口。只改变未初始化数据的判定，沿用已有 COFF 身份与错误类型。

## 3. 技术栈

Windows x64 MSVC，PowerShell、Rust、cargo t。Windows 原号 1406 改为 1417。以下在途工作树、分支和材料沿用原物理名称，按本案及基面 `25d0ae1ffa` 核对。D:/autostack/.wt/lang-1406/auto-lang，plan-1406-dev，同组 auto-down，材料 D:/autostack/plan-artifacts/plan-1406/auto-lang/r01。低并发并行，超时空闲复验。

## 4. 需求分析与背景调查

参照[规范入口](../specs/overview.md)、[旧 COFF 条款](../specs/auto-ac/linux-native-platform.md)、[1385](archive/1385-m35-ac-native-target-identity.md)、[W2](../design/strategy/v06-m35-delivery-roadmap.md#w2)、[微软 PE/COFF 节表说明](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format#section-table-section-headers)。1400 r04 bss4 实测 569 B AMD64 COFF，.bss 65536、原始指针 0、标志 c0100080，写入成功，重开读取被原始窗口检查拒绝。微软说明纯未初始化节的数据指针及大小宜为零，当前对象发射器在大小字段记录分配量。以实际产物为兼容范围。生产 console 不走单元缓存，探针用对象内容摘要作为独立测试指纹。

## 5. 详细设计

- 核 crates/av/src/coff_admission.rs::check_coff_relocatable、crates/native/src/cache.rs 的 A09 两个读取入口、typed_session 与 typed_pipeline 的既有消费。
- 只在原始指针为零且内容类型位仅为 IMAGE_SCN_CNT_UNINITIALIZED_DATA 时，不把大小解释成文件窗口。标志位与节名相互独立。非零指针、实存数据、混合内容、表内与越界窗口仍按原规则。不能跳过同节重定位或后续表。
- 在 crates/native/tests/cases/cache_tier.rs 增加生产发射和 A09 冷写、重开、按键及按 ID 还原检查，覆盖独立坏件与原件重读。保留既有控制。不得改变格式版本、生产路由、指纹、预算、Windows 原始样本或 Linux/WSL 边界。

### 规范增量

SD-01 · docs/specs/auto-ac/linux-native-platform.md 的旧 COFF 边界一段，由“不豁免”更新为上述有限兼容条件和 console 生产边界。AC-01、02、04。无 ELF、目标、链接或 ABI 变化。路线和验收状态单列维护。

## 6. 测试设计

V-01 复用 1400 r04 精确源码和原件摘要，在本案同版重放，核初始拒绝和修复后实物逐字节恢复。V-02 原生回归覆盖有效无原始数据、非零指针越界、表内、混合位、重定位越界，核首败与同版合法邻例。V-03 在冻结提交以 cargo t --list、--select-only、--prepare-only --debug-tools 和受核验的 fixed-tests.py 归档入口跑 ace-native 与 ace-av 的 Windows 适用集，按 1400 r04 精确排除 13/5 个跨目标样本，另保留性能和原忽略。核完整组子记录。补验 case-ac-language-parity、Win64-v3 错轴及损坏件、auto-test-cases 43 项。V-04 独立复审、合入和回交各线。均待执行，实测见 §9。

## 7. 验收标准

AC-01 work · V-01、02。真实对象重开可读。AC-02 work · V-02、03。越界及错误状态准确拒绝，原件未受损，原生和 AV 消费无回归。AC-03 review · 独立复审差异、告警、证据、新增单例 10 秒门与 SD。AC-04 merge · V-03、04。冻结并集、更新规范、交接、归档与清理。

## 8. 执行步骤

- [ ] T-01 work · 核失败原件、生产边界和 Windows 选择。V-01，AC-01。
- [ ] T-02 work · 接 T-01，增加真实对象回归及严格反控，确认原失败。V-02，AC-01、02。
- [ ] T-03 work · 接 T-02，修复 COFF 检查并核定向反例。V-01、02，AC-01、02。
- [ ] T-04 work · 接 T-03，固定组和真实消费者复验。V-03，AC-02。
- [ ] T-05 review · 接 T-04，冻结提交独立复核。AC-03。
- [ ] T-06 merge · 接 T-05，核冻结门、SD-01、W2/W4 和清理。V-04，AC-04。

## 9. 复审记录

2026-12-20 · stage: new · r1 · outcome: pass · next: work。已获用户明确授权。前置 1416 commit 3167f093cf 已核原组 43/43。

## 10. 待澄清事项

无。范围外的失败按责任单列。
