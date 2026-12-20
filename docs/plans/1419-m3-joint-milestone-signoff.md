---
plan_id: PLAN-1419
status: drafting
feature_name: M3 J03 · Aunix 首代发行与语言候选跨仓联签
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-ac, auto-av, auto-a2r]
current_step: 0
total_steps: 7
---

# [PLAN-1419] M3 J03 · Aunix 首代发行与语言候选跨仓联签

## 0. 变更摘要

由 auto-lang 汇合 [J01 语言签收](1418-m3-language-candidate-acceptance.md)与 J02 安装态签收，回答同一组软件、应用和镜像能否共同通过 M3。本轮仅分配编号和起草。J01、J02 都依赖 D06，可并行取证，J03 最后给出联合结论。

## 1. 目标

让每一项承诺都能追到交付仓、实际采用版本、终态和复审结论。交 M4 一份可重建的候选清单、已验范围、保留边界及回退入口。任一必验项缺证时列明责任人与解除条件。

## 2. 架构方案

以 D06 冻结清单为基准，每个仓绑定独立 Git 提交、实际依赖锁和被消费的包摘要。用交付单元、应用、目标、执行后端、窗口方式、系统代际及检查身份关联证据。多个单元可以引用一次实跑，按实际身份去重。发行仓核镜像与代际，auto-os 和应用仓核安装态，UI 与 Man 核真实入口，Lang 核语言、工具及汇总。修复仍由原责任仓交付。

## 3. 技术栈

Windows 主检出负责计划和规定的批量窗口。拟用 `D:/autostack/.wt/lang-1419/auto-lang`、`plan-1419-dev` 和同组 auto-down。实施时登记 `D:/autostack/plan-artifacts/plan-1419/`。Aunix x86-64 由专用目标环境独立验证，Windows 不运行 Linux 或 WSL 用例。不得把 Spark ARM64、SSH 结果或 Live 预览当作已安装系统的现场记录。

## 4. 需求分析与背景调查

- 基面 `aec4456a87`。参见[仓库总览](../specs/overview.md)、[Design 78 §7](../design/78-v06-aace-and-product-architecture.md#m3-aunix)、[同版规则 §11](../design/78-v06-aace-and-product-architecture.md#m3-wave5)及[M3 Wave 6](../design/strategy/v06-m3-delivery-roadmap.md#wave-6)。按 [Design 83 的过渡分工](../design/83-spark-native-linux-and-arm64.md#windows-acceptance)，沿用 J01、J02 的两端清单。M3.5 的 [S5d](1420-m35-joint-milestone-signoff.md)独立验收，只有被 M3 采用的输入才参与本案版本核对。
- 本仓 A01～A09 和 B10 共 25 案已归档。[历史横审](../reviews/m3-quality-2026-12-19.md)只覆盖 F1～F8。当前没有 D06、J01 和 J02 的同版终签。归档、分组通过和候选通过分别记账。
- [批量收据](.last-batch-regression.json)当前覆盖 `f9486f370d`，34/35。S-07 及后续摘要修复的定向结果保留，正式联签须核后续真实批次。不得用历史分组总数替代当前发现或遗漏的消费者。

## 5. 详细设计

1. **清点交付。** 从[六波分工和外仓交接表](../design/strategy/v06-m3-delivery-roadmap.md#windows-allocation)逐行核 A 24、B 10、C 7、D 6、J 3，共 50 主项。J03 自身记录本次复审与交付，不要求自己先归档。B10 只计一次。C01 首发 Notes、Explorer、AutoTerm、Launcher、Settings，Counter 独立作平台样本。C08～C10 只按批准的选版增列。拆成多份仓内计划时保留父项身份。
2. **核两份输入。** J01 给出 Windows 与 Aunix x64 的三端并集、标准库、P0/P1、未配对与批准例外。J02 按 D06 的 ISO、启动项、安装清单、系统代际与包摘要核 I01～I05、U01、R01～R03、F01～F02。复查空盘安装、脱离介质启动、登录与解锁、中文输入、业务保存重开、更新、两类回退、失败恢复和数据兼容。
3. **核实际消费。** 对 Counter、Notes 分核 AV 开发和 A2R 预编译各自的独立窗、RQHost。追到事件执行者、服务和回收。复核 Launcher → Explorer → AutoTerm 在指定目录完成文件操作，以及软件管理安装、更新、卸载用户范围软件并保护预装项。桌面直接 AC 按 B10 明列可比范围。若采用 Spark 制备的发行件，核 OS-100 H3 与 OS-102 H4 的同件关系。
4. **处理变化。** 对比冻结后各仓提交、未编号修复和实际锁。只有文档等不影响输入的变化可附依据复用。ABI、工具、运行库、程序包、宿主或镜像改变时，由 D06 更新清单并退回受影响的 A09、J01、J02 或应用检查。保留旧结果、首次失败、最小反例、修复与重放。承诺范围内的未决项不得转成批准差异。
5. **交付。** 报告记录实测提交与最终签收提交之间的差异、M4 接收对象和 M3 阶段标签的拟定目标。只在另获发布授权后按各仓流程建标签并回读。不得在本案提前发布正式 v0.6。

### 规范增量

本案核验已交付合同，无新增语言或运行时行为，SD 为空。交付后只更新 [M3 路线](../design/strategy/v06-m3-delivery-roadmap.md#wave-6)、[版本路线](../roadmap-v0.6.md#v06-m3)和本案报告的实际状态。

## 6. 测试设计

以下均为拟执行检查。负控只在材料副本进行，不改写原件、标签或系统代际。

| ID | 验证动作 | 应观察到的结果 |
|---|---|---|
| V-01 | 对每仓执行 `git rev-parse HEAD`、`git merge-base --is-ancestor <采用提交> <签收提交>`、`git diff --name-status <采用提交> <签收提交>`。用 `Get-FileHash -Algorithm SHA256` 核包与清单 | 记录实际基线及差异。换一个锁或同名包、删一个主项、重复计 B10 均被识别。重写历史须另核内容和依赖等价 |
| V-02 | 从 J01 逆查一条 AV、一条 AC 和一条 A2R 至原 oracle 和终态，复核全量键差。抽换目标或将 SKIP 写为通过 | 版本不符或虚报会阻止签收。批准范围外条目与未执行保持区分 |
| V-03 | 从 J02 追溯两款四格样本、两条业务链、更新及恢复前后版本。移除恢复结果，或用 Live、SSH 替换实机 | 必验记录缺失时拒收，重新提供相同候选实证后才可继续 |
| V-04 | 在 Windows 主检出核 `covered_commit`，按仓规单实例 `cargo t all`。核准备、真实执行、清理耗时、退出码、子校验、未跑项及原条件排除。按 J01 补查三端和 ACE 专组 | 只有适用检查及子项均通过的有效同版收据可复用。性能与图形全量按原独占安排，外仓结果由原仓复审 |
| V-05 | 模拟签收后替换一个依赖或撤掉一仓复审，回查变更传播与回退清单 | 受影响结论撤销，未变消费者有依据复用。真实阻断关闭后复查全部依赖 |

## 7. 验收标准

- AC-01 · work · V-01。50 主项和已选增量逐一有主责、版本及状态，无同名错件或重复计数。
- AC-02 · work · V-02、03。J01、J02 与 D06 同版，签收和例外有具名依据，所有必做项有真实结果。
- AC-03 · work · V-04、05。批量窗口和分仓复审完整，适用首败均已解决，未验及范围外条目单列。
- AC-04 · review · 独立复核 AC-01～03、关键反控和最终差额，没有漏项或未经批准的延后。
- AC-05 · merge · 冻结输入无未核变化，报告与 M4 接收清单可追溯，标签实际状态准确，完成归档和清理。

## 8. 执行步骤

- [ ] T-01 · work · 获执行授权后，按 §3 建树登记。核 C01 和六波分工，建立主项与仓内计划对照。V-01，AC-01。
- [ ] T-02 · work · 接 T-01、D06。逐仓锁定候选，核提交、锁、制品和恢复包。V-01，AC-01。
- [ ] T-03 · work · 接 T-02、J01、J02。核对两端清单、四格、两条业务链及安装恢复实证。V-02、03，AC-02。
- [ ] T-04 · work · 接 T-03。核批量收据、各仓独立复审、首败及补验。V-04，AC-03。
- [ ] T-05 · work · 接 T-04。重算差额并执行副本反控，形成联合结论及 M4 交接草稿。V-05，AC-03。
- [ ] T-06 · review · 接 T-05。独立复核并写入 `docs/reviews/plan-1419.md`。V-01～05，AC-04。
- [ ] T-07 · merge · 接独立复审通过。核最终提交差额，交付 `docs/reports/plan-1419.md`，更新两级路线，归档并按守卫清理。AC-05。

## 9. 复审记录

2026-12-20 · stage: new · PLAN-1419 r1 · outcome: pass · next: work（待执行授权）。用户授权在 Windows 统一取号并起草 M3、M3.5 遗漏计划。本案仍为 drafting，未执行、未签收、未发布。

**2026-12-20 · 排期核对**　[顺序 6 · Windows](../design/strategy/v06-m3-m35-execution.md#windows)。J03 在 J01、J02 都交回同版结论后复核差额、批量回归和联合签收。 接 1418 与 OS-109，二者均须绑定 OS-108。 本次仅更新分工，未新增实测或签收。

## 10. 待澄清事项

发行仓与 auto-os 交 D06、J02 的正式编号和同版收据后，分别解除 T-02、T-03 的输入限制。若 C01 范围变化，由选版负责人明确取舍并重算分母。阶段标签名称与操作授权由发布负责人确认。
