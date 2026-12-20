---
plan_id: PLAN-1421
status: drafting
feature_name: Windows 固定组 TestCase 清单重放与计时修复
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case]
current_step: 0
total_steps: 6
---

# [PLAN-1421] Windows 固定组 TestCase 清单重放与计时修复

## 0. 变更摘要

Windows 主办的测试工具支持案。合并处理 [D-1372-01 与 D-1385-02](KNOWN-DEBT-AND-RISKS.md)。本轮仅获准统一取号和起草，未授权实施。

## 1. 目标

原 11 组用一份官方清单一次重放，965 的 15 项实际执行。开启 `--timings` 后能输出正确耗时和退出码，严格保留工具、用例及运行结果的准入检查。

## 2. 架构方案

沿用固定组选择、先归档再准备工具、验签后只读执行的流程。制备端按 TestCase 实际选择绑定工具，计时端按执行记录归集。保留 `--run-prepared` 重放整份清单的行为，不增加子集模式。

## 3. 技术栈

Windows x64 MSVC、PowerShell 7、Python、Cargo、nextest 和 auto-case。实施专树 `D:/autostack/.wt/lang-1421/auto-lang`，分支 `plan-1421-dev`，同组 auto-down。开工登记唯一材料根 `D:/autostack/plan-artifacts/plan-1421/auto-lang`，记明负责人、用途和在途状态。

## 4. 需求分析与背景调查

基面 `aec4456a87`。依据[规范总览](../specs/overview.md)、[固定组准备与执行](../specs/auto-test-case/module-selection.md)、[Design 81 §3](../design/81-q0-test-cost-and-daily.md)、[计时指南](../guides/q0-test-cost.md)及 [M3.5 D1](../design/strategy/v06-m35-delivery-roadmap.md#d1)。本案只改 auto-lang 固定组驱动和回归，W1、W2、W4 按实际采用提交验收。

- [1372 §9](archive/1372-m3-error-unwind-and-writeback.md) 的 `final-02` 在运行前报 `missing or ambiguous case-parent`，退出 2。拆单后 10 组 8173 项和 965 单跑 15 项通过，仅作历史对照。[组表](../../scripts/test-groups.toml)中 965 无 target 且 `tools=[]`。[驱动](../../scripts/fixed-tests.py)的 `prepare_plan` 仅为 target 视图按清单配工具，`execute_plan` 还会把 965 和 `check=a2py` 的已验条目丢弃，让 `run_case` 再走准备路径。
- [1385 §9](archive/1385-m35-ac-native-target-identity.md) 的 `1385-g04/verify` 两组均通过，随后 [fixed_cost.summarize](../../scripts/test-governance/fixed_cost.py) 读缺失的 `suite` 退出 2。`run_case` 返回报告结果行，[execution_key](../../crates/auto-test-cases/src/lib.rs) 按 suite ID、suite 摘要、case、check 拼接。计时不能把 inventory 行当成报告行。

## 5. 详细设计

1. `prepare_plan` 对整套、check 和 target 三种 case 入口都先绑定同一受验 `case-parent`，再以 `case_inventory` 的 RUN 行和 [case_tools](../../scripts/test-governance/prepare_tools.py) 求工具并保留显式依赖。核 965 的 AV 与 av-providers、A2PY 的实际工具、legacy 域禁用 ACE 工具。保留摘要、收据、profile 与环境绑定。
2. `verify_prepared` 和 `execute_plan` 拒绝无绑定、歧义、旧件与篡改。重放时将已验条目传给 `run_case`，照原规则核选中工具和输出域。不得借用邻组收据、回退默认程序或在运行段构建、下载。未制备入口保留原行为。
3. `summarize` 从实际检查的 `execution_key` 取 suite 身份，核同名跨套件不覆盖，按 `duration_ms` 换算秒。保留既有合法记录和 Rust、Python 口径，跳过 SKIP、NOT_RUN 和不可观察用时。畸形身份须可诊断，不能伪造耗时或掩盖失败。

### 规范增量

SD 为空。恢复已约定的只读重放、身份拒绝和计时，不改 CLI、报告格式、产品行为或测试分母。收尾分别回填两条债务和验收引用，不新增路线交付单元。

## 6. 测试设计

以下均待执行。每轮 `$P` 指向材料根下独立新目录，显式设置工具链并核机器占用。

- V-01 在干净基面核 `cargo t --list` 与下方 `--select-only`，用最小回归分别复现 965 缺父工具和真实检查行缺 suite。保留失败阶段、首败和退出码。
- V-02 用 965 单组、混合组、A2PY check、target、legacy 和无 RUN 行核绑定与隔离。只在副本上移除父工具、换成另一父工具、篡改工具或配置摘要、删必需 AV 工具。应具名拒绝，不能执行受影响检查或触发补建。原件恢复后必须可重放。
- V-03 用真实形状的检查行核同名不同 suite、零耗时、缺时长、原跳过与坏键。另注入子项失败，确认总门保持失败。核 `timings.json` 逐项和模块数值，准备耗时不重复计入。原 1385 两组 `ace-native case-ac-language-parity` 以同一对输入带 `--timings` 回归。
- V-04 在 [test_fixed_groups.py](../../scripts/tests/test_fixed_groups.py) 与 [test_ace_cost_report.py](../../scripts/tests/test_ace_cost_report.py) 增回归，跑 `cargo t infra-fixed infra-ace-cost-report --out "$P/infra"`。
- V-05 冻结后按 1372 原 11 组使用官方入口。每条命令核退出码，失败保留原轮。

```powershell
$groups = @(
  'ace-av','ace-native','ace-a2x','ace-lowering','ace-source','ace-adapters',
  'case-av-language-parity','case-ac-language-parity','case-a2r-language-parity',
  'case-a2py-language-parity','case-ace-m2-control-effects-965'
)
cargo t @groups --select-only
cargo t @groups --prepare-only --out "$P/prep"
cargo t @groups --run-prepared "$P/prep/prepared.json" --timings --out "$P/run"
```

Windows 不执行 Linux、WSL 或正式性能。制备前逐名核混合用例，参照 [1400 r04](1400-m35-windows-native-abi-acceptance.md) 的 AV 五项和 Native 十三项，按当前源码查增量。若默认选择仍包含上述用例，在驱动准备清单前按仓规具名排除，核 Windows 孪生例保留。仅处理本次并集涉及的既有平台裁定。不得修改生成清单、缩小其余组或靠跳过整组通过。原忽略、平台排除、未选及未执行分别列明。

## 7. 验收标准

- AC-01 · work · V-01、02。三种视图都能从已验条目重放，负控均按原因拒绝，原件可恢复。
- AC-02 · work · V-03、04。混合计时不改变终态，检查归属与秒数可逐行复算，原两组和治理组通过。
- AC-03 · review · 独立核调用路径、目标排除、负控、遗漏、格式、告警和 SD。不得以拆单、改清单或去掉计时替签。
- AC-04 · merge · V-04、05。原 11 个条目一次重放，965 为 15/15，所有组及适用子校验通过。实跑键与同版清单相等，无漏跑、包装错误，父退出 0、`gate_passed=true`、计时完整。记录提交、依赖、环境、命令、分阶段及总耗时、各组分母、首败和重放、prepared/results/timings 的 SHA-256。

## 8. 执行步骤

- [ ] T-01 work · 授权后建专树，核 §4 基面、组表和平台名单，复现两处失败。V-01，AC-01、02。
- [ ] T-02 work · 接 T-01，修复 fixed-tests.py 准备和重放，补绑定、平台及拒绝回归。V-02，AC-01。
- [ ] T-03 work · 接 T-01，修复 fixed_cost.py 计时和归属，补混合报告回归。V-03，AC-02。
- [ ] T-04 work · 接 T-02、03，核两组实跑和完整治理组，冻结差异。V-03、04，AC-01、02。
- [ ] T-05 review · 接 T-04，独立复核实际提交及验证边界。AC-03。
- [ ] T-06 merge · 接 T-05，核冻结并集与真实终态，复用同版证据，核批次是否到期。分别闭债、折叠证据、归档，按仓规守卫清理与登记。V-04、05，AC-04。

## 9. 复审记录

2026-12-20 · stage: new · PLAN-1421 r1 · outcome: pass · next: 待用户批准后进入 work T-01。仅核对历史记录、源码和命令，尚未实施、验证、复审或合并。

## 10. 待澄清事项

无技术决策待定。若核查发现必须改变公共合同，由固定组负责人先提交范围调整，获批准后再执行相关步骤。
