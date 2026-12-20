---
plan_id: PLAN-1421
status: archived
feature_name: Windows 固定组 TestCase 清单重放与计时修复
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
supersedes_spec_components: []
new_spec_components: [SD-01@docs/specs/auto-test-case/module-selection.md]
touched_goals: []
affects: [auto-test-case]
current_step: 6
total_steps: 4
---

# [PLAN-1421] Windows 固定组 TestCase 清单重放与计时修复

## 0. 变更摘要

Windows 主办的测试工具支持案。合并处理 [D-1372-01 与 D-1385-02](../KNOWN-DEBT-AND-RISKS.md)。起草时仅获准取号；2026-12-20 用户以“完成计划 1421”授权实施。

## 1. 目标

原 11 组用一份官方清单一次重放，965 的 15 项实际执行。开启 `--timings` 后能输出正确耗时和退出码，严格保留工具、用例及运行结果的准入检查。

## 2. 架构方案

沿用固定组选择、先归档再准备工具、验签后只读执行的流程。制备端按 TestCase 实际选择绑定工具，计时端按执行记录归集。保留 `--run-prepared` 重放整份清单的行为，不增加子集模式。

## 3. 技术栈

Windows x64 MSVC、PowerShell 7、Python、Cargo、nextest 和 auto-case。实施专树 `D:/autostack/.wt/lang-1421/auto-lang`，分支 `plan-1421-dev`，同组 auto-down。开工登记唯一材料根 `D:/autostack/plan-artifacts/plan-1421/auto-lang`，记明负责人、用途和在途状态。

## 4. 需求分析与背景调查

基面 `aec4456a87`。依据[规范总览](../../specs/overview.md)、[固定组准备与执行](../../specs/auto-test-case/module-selection.md)、[Design 81 §3](../../design/81-q0-test-cost-and-daily.md)、[计时指南](../../guides/q0-test-cost.md)及 [M3.5 D1](../../design/strategy/v06-m35-delivery-roadmap.md#d1)。本案只改 auto-lang 固定组驱动和回归，W1、W2、W4 按实际采用提交验收。

- [1372 §9](1372-m3-error-unwind-and-writeback.md) 的 `final-02` 在运行前报 `missing or ambiguous case-parent`，退出 2。拆单后 10 组 8173 项和 965 单跑 15 项通过，仅作历史对照。[组表](../../../scripts/test-groups.toml)中 965 无 target 且 `tools=[]`。[驱动](../../../scripts/fixed-tests.py)的 `prepare_plan` 仅为 target 视图按清单配工具，`execute_plan` 还会把 965 和 `check=a2py` 的已验条目丢弃，让 `run_case` 再走准备路径。
- [1385 §9](1385-m35-ac-native-target-identity.md) 的 `1385-g04/verify` 两组均通过，随后 [fixed_cost.summarize](../../../scripts/test-governance/fixed_cost.py) 读缺失的 `suite` 退出 2。`run_case` 返回报告结果行，[execution_key](../../../crates/auto-test-cases/src/lib.rs) 按 suite ID、suite 摘要、case、check 拼接。计时不能把 inventory 行当成报告行。

## 5. 详细设计

1. `prepare_plan` 对整套、check 和 target 三种 case 入口都先绑定同一受验 `case-parent`，再以 `case_inventory` 的 RUN 行和 [case_tools](../../../scripts/test-governance/prepare_tools.py) 求工具并保留显式依赖。核 965 的 AV 与 av-providers、A2PY 的实际工具、legacy 域禁用 ACE 工具。保留摘要、收据、profile 与环境绑定。
2. `verify_prepared` 和 `execute_plan` 拒绝无绑定、歧义、旧件与篡改。重放时将已验条目传给 `run_case`，照原规则核选中工具和输出域。不得借用邻组收据、回退默认程序或在运行段构建、下载。未制备入口保留原行为。
3. `summarize` 从实际检查的 `execution_key` 取 suite 身份，核同名跨套件不覆盖，按 `duration_ms` 换算秒。保留既有合法记录和 Rust、Python 口径，跳过 SKIP、NOT_RUN 和不可观察用时。畸形身份须可诊断，不能伪造耗时或掩盖失败。

### 规范增量

SD 为空。恢复已约定的只读重放、身份拒绝和计时，不改 CLI、报告格式、产品行为或测试分母。收尾分别回填两条债务和验收引用，不新增路线交付单元。

## 6. 测试设计

以下均待执行。每轮 `$P` 指向材料根下独立新目录，显式设置工具链并核机器占用。

- V-01 在干净基面核 `cargo t --list` 与下方 `--select-only`，用最小回归分别复现 965 缺父工具和真实检查行缺 suite。保留失败阶段、首败和退出码。
- V-02 用 965 单组、混合组、A2PY check、target、legacy 和无 RUN 行核绑定与隔离。只在副本上移除父工具、换成另一父工具、篡改工具或配置摘要、删必需 AV 工具。应具名拒绝，不能执行受影响检查或触发补建。原件恢复后必须可重放。
- V-03 用真实形状的检查行核同名不同 suite、零耗时、缺时长、原跳过与坏键。另注入子项失败，确认总门保持失败。核 `timings.json` 逐项和模块数值，准备耗时不重复计入。原 1385 两组 `ace-native case-ac-language-parity` 以同一对输入带 `--timings` 回归。
- V-04 在 [test_fixed_groups.py](../../../scripts/tests/test_fixed_groups.py) 与 [test_ace_cost_report.py](../../../scripts/tests/test_ace_cost_report.py) 增回归，跑 `cargo t infra-fixed infra-ace-cost-report --out "$P/infra"`。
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

Windows 不执行 Linux、WSL 或正式性能。制备前逐名核混合用例，参照 [1400 r04](../1400-m35-windows-native-abi-acceptance.md) 的 AV 五项和 Native 十三项，按当前源码查增量。若默认选择仍包含上述用例，在驱动准备清单前按仓规具名排除，核 Windows 孪生例保留。仅处理本次并集涉及的既有平台裁定。不得修改生成清单、缩小其余组或靠跳过整组通过。原忽略、平台排除、未选及未执行分别列明。

## 7. 验收标准

- AC-01 · work · V-01、02。三种视图都能从已验条目重放，负控均按原因拒绝，原件可恢复。
- AC-02 · work · V-03、04。混合计时不改变终态，检查归属与秒数可逐行复算，原两组和治理组通过。
- AC-03 · review · 独立核调用路径、目标排除、负控、遗漏、格式、告警和 SD。不得以拆单、改清单或去掉计时替签。
- AC-04 · merge · V-04、05。原 11 个条目一次重放，965 为 15/15，所有组及适用子校验通过。实跑键与同版清单相等，无漏跑、包装错误，父退出 0、`gate_passed=true`、计时完整。记录提交、依赖、环境、命令、分阶段及总耗时、各组分母、首败和重放、prepared/results/timings 的 SHA-256。

## 8. 执行步骤

- [x] T-01 work · 授权后建专树，核 §4 基面、组表和平台名单，复现两处失败。V-01，AC-01、02。[✅ 2026-12-20：专树 `D:/autostack/.wt/lang-1421/auto-lang`（`plan-1421-dev`，基面 `0f7dfb336c`，auto-down 兄弟 `48cd962`），材料根 `D:/autostack/plan-artifacts/plan-1421/auto-lang/` 已登记。两处失败在干净基面复现，见 §9 V-01。]
- [x] T-02 work · 接 T-01，修复 fixed-tests.py 准备和重放，补绑定、平台及拒绝回归。V-02，AC-01。[✅ 2026-12-20：`77d5fa9883`。三种视图准备时绑定同一父工具，校验与重放按条目拒绝；Windows 具名排除 18 例 Linux 混合例。回归 `PreparedCaseViews` 6 例、`WindowsTargetExcludes` 2 例，基线红/修复绿。真实清单副本负控 6/6，见 §9 V-02。]
- [x] T-03 work · 接 T-01，修复 fixed_cost.py 计时和归属，补混合报告回归。V-03，AC-02。[✅ 2026-12-20：`77d5fa9883`。`summarize` 改从 `execution_key` 取 suite，旧行可读，畸形与重复键具名报错。回归 `CheckTimingIdentity` 4 例。真实 11 组混合计时逐项复算，见 §9 V-03。]
- [x] T-04 work · 接 T-02、03，核两组实跑和完整治理组，冻结差异。V-03、04，AC-01、02。[✅ 2026-12-20：冻结 `77d5fa9883`；`infra-fixed` 148/148、`infra-ace-cost-report` 67/67，exit 0。`ace-native` + `case-ac-language-parity` 两端在 V-05 同一轮内。见 §9 V-04。]
- [x] T-05 review · 接 T-04，独立复核实际提交及验证边界。AC-03。[✅ 2026-12-20：独立子代理复审 **final pass**，无阻断发现；AC-01～03 满足，AC-04 部分满足（用户裁定）。正式复审 [plan-1421.md](../../reviews/plan-1421.md)，复审提交 `0cacf0fb08`（仅文档）。]
- [x] T-06 merge · 接 T-05，核冻结并集与真实终态，复用同版证据，核批次是否到期。分别闭债、折叠证据、归档，按仓规守卫清理与登记。V-04、05，AC-04。[✅ 2026-12-20：master 快进到 `a7f6d58990`；两条债务分别关闭；材料折叠后整目录删除；worktree、分支、组目录经守卫移除。AC-04 部分满足（用户裁定），见 §9。]

## 9. 复审记录

2026-12-20 · stage: new · PLAN-1421 r1 · outcome: pass · next: 待用户批准后进入 work T-01。仅核对历史记录、源码和命令，尚未实施、验证、复审或合并。

**2026-12-20 · stage: work · PLAN-1421 r1 · outcome: work 完成，交独立复审**。实施树 `D:/autostack/.wt/lang-1421/auto-lang`，分支 `plan-1421-dev`，基面 `0f7dfb336c`；实现提交 `77d5fa9883`（冻结面），债务关闭 `3b2b886a1c`（仅文档）。依赖：auto-down 兄弟 `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`。环境：Windows x64 MSVC、rustc 1.98.0（`88d9e12ae`）、cargo 1.98.0、cargo-nextest 0.9.138、Python 3.14.2、机器 VISUS、20 逻辑核。全部材料在 `D:/autostack/plan-artifacts/plan-1421/auto-lang/`（merge 收尾删除）。Linux、WSL 与正式性能未执行。

**V-01 · 基线复现（干净 `0f7dfb336c`，`v01/`）**。`cargo t --list` 与 11 组 `--select-only` 均 exit 0（11 个条目：6 nextest、4 个 target/check 视图、965 整套 `tools=[]`）。965：`--prepare-only` exit 0、0.370 s，条目工具为空；`--run-prepared … --timings` **exit 2**、0.462 s，`PREPARATION_REQUIRED: missing or ambiguous case-parent`。`case-ac-language-parity`：准备 exit 0、229.679 s（冷构建 case-parent 70.87 s、av-providers 65.31 s、mn 87.82 s）；重放组 PASS（636 执行）后 `fixed tests: 'suite'`，**exit 2**、106.511 s。真实报告行键为 `action/adapter/case/check/detail/duration_ms/execution_key/identity/status/tier`，无 `suite`。

**V-02 · 绑定与拒绝（`v02/`，冻结面真实清单 `v05/prep/prepared.json` 的副本）**。六个副本经官方 `--run-prepared` 入口：去父工具 exit 2 `TestCase entry without a bound case-parent`；换成另一父路径、删父环境各 exit 2 `unbound case-parent`；改 AV 工具摘要 exit 2 `tool artifact missing or tampered`；改配置摘要 exit 2 `fixed configuration changed since preparation`；删必需 AV 工具（单 965 条目副本）exit 1，`result.json` 记 `selected TestCase tool set was not prepared`。六项均零运行命令、零构建日志，合计 4.755 s；原清单 SHA-256 `b30f7de2256f02baefb011a62628cd60f3270f46c6956ce75ddc8b145429e65a` 前后不变，原件随后在 V-05 可重放。A2PY check、target、legacy（准备期拒绝 ACE 工具）、无 RUN 行与歧义父工具由单元回归覆盖（`PreparedCaseViews`）。首轮控制脚本只在 stdout 找原因而误判一项（`v02/copies/`，行为本身正确），修正读 `results.json` 后为 `copies-02/`。

**V-03 · 计时（V-05 同一轮，`v05/run/`）**。`timings.json` 正常产出：8219 条用例观测与原始 `results.json` 逐项复算相等（缺 0、错 0），1273 个模块累计精确；`language` 套件四视图累计 2838.546 s（含重叠，非墙钟）。工具构建/预热收据均标“单独准备”，不重复计入执行。`timings.complete` 随总门为 false，未因计时转绿。`ace-native`（544）与 `case-ac-language-parity`（636）在同一对输入上带 `--timings` 通过，替代 1385 `1385-g04/verify`。

**V-04 · 治理组（冻结面，`v04/`）**。`cargo t infra-fixed infra-ace-cost-report --out v04/infra` exit 0、30.161 s（驱动 29.697 s）：`infra-fixed` 148/148、`infra-ace-cost-report` 67/67，无跳过、无失败，最慢单例 1.726 s。

**V-05 · 原 11 组一次重放（冻结面，`v05/`）**。`--select-only` exit 0、0.167 s。`--prepare-only --out v05/prep` exit 0、820.163 s（准备 819.769 s）：11 个条目，五个 TestCase 视图绑定同一 `case-parent`，965 条目工具 `case-parent`/`av`/`av-providers`，A2PY 保留声明的 `a2x-python-debug`。`--run-prepared … --timings --out v05/run` **exit 1**、1038.251 s（驱动 1035.360 s），`gate_passed=false`，`source_state` 与 prepared 同为 `57ac634b56d62932…`。分组：`ace-av` 2624 PASS（原忽略 1）、`ace-native` 544（原忽略 2）、`ace-a2x` 718（原忽略 15）、`ace-lowering` 12、`ace-source` 1449（原忽略 1）、`ace-adapters` 130（原忽略 6）、`case-av-language-parity` 753 执行中 **751 PASS / 2 ERROR**、`case-ac` 636、`case-a2r` 670、`case-a2py` 668（原 SKIP 2）、**965 为 15/15 PASS**；合计 8219 执行、nextest 侧 0 not_run、子校验全有效。四个语言视图报告各 3104 行，未选行为 NOT_RUN，原 SKIP 未动。**首败**：`py.slicing.1127.numpy-torch:av` 与 `py.float-args.1129.torch-lr-computed:av` 报 `infra failure`（`av.resource.execution-wall`：foreign call / console preparation exceeded wall budget，各约 8.8 s）。**隔离重放**：同份已备工具 `auto-case run --target av --case <名>` 两例均 PASS（exit 0，2040 ms / 3365 ms，11.053 s / 13.053 s），归环境时序，与本计划改动无关。按 1372 先例保留首败原轮；**2026-12-20 用户裁定不再跑 r2，以 r1 加隔离重放进入独立复审**，故 AC-04 的“父退出 0、`gate_passed=true`”一次全绿**未取得**，不以拆单、改清单或去计时替签。

**平台排除（2026-11-14 裁定）**。发现清单（`list-01/`，六组 591.591 s）核得 18 例仍在 Windows 默认选择：AV 五项（`console_load_1041` 两例、`stdlib_assembly_1043` 两例、`mac_sysplat_1257` 一例）与 Native 十三项（`mn_target::plan1385_tests` 的 Linux 目标生成/准入/ISA 选择）。按当前源码无增量。nextest 0.9.138 的 `test(=…)` 只认测试路径（`package::binary::test` 形式选到 0 项，`namecheck/`），故 `WINDOWS_TARGET_EXCLUDES` 存测试路径。排除后 `ace-av` 2629→2624、`ace-native` 557→544，Windows 孪生例（`plan1385_v01_legacy_targets…`、`…windows_unit_lane…`、`…unknown_or_malformed…`、`elf03_windows_twin_real_pe`）保留；其余组未缩小，组表与生成清单未改。原忽略 25、平台排除 18、正式性能过滤与未选（NOT_RUN）分别列明，未执行为 0。

**哈希**。`prepared.json` `b30f7de2256f02baefb011a62628cd60f3270f46c6956ce75ddc8b145429e65a`；`results.json` `d79393b591d0bb886d5381a3f1df21eddda9f17466a51e6e959627408de66aaf`；`timings.json` `eaa90b4ffb2163e682190062448b63dbe6d69738474a1167703711e72b79d504`；负控 `controls.json` `887ce74a4d820c7053c0a9f1c3a0b662b82b18a73c86e68c9cd6d159ef5eb8ba`。资源：后代 CPU 5032.094 s，驱动 CPU 49.344 s，Job 峰值 11.23 GB。

**SD**：`docs/specs/auto-test-case/module-selection.md` 新增“TestCase 三种视图的 prepared 绑定与计时归属（PLAN-1421 SD-01）”，`frontmatter` 的 `new_spec_components` 留空待复审填写。**遗留**：AC-04 一次全绿未取得（见上）；`ace-native` 组内 13 例 Linux 腿与 AV 5 例改由驱动排除后，不再出现在结果的 `excluded` 计数中，仅可从选择表达式与发现清单核对。

**2026-12-20 · stage: review（final） · PLAN-1421 r1 · reviewer_identity: 独立复审子代理（独立上下文；对实现、测试、规范、计划与冻结证据只读，未重跑并集，仅跑两份 Python 单测与只读复算） · reviewed_commit: `3b2b886a1c`（实现与证据冻结面 `77d5fa9883`） · review_record_commit: `0cacf0fb08`（仅文档，[plan-1421.md](../../reviews/plan-1421.md)） · outcome: final pass**。AC-01、02、03 PASS；**AC-04 部分满足**：实质面（官方 11 条目一次重放、965 15/15、8219 执行、0 漏跑、0 包装错误、同版绑定、计时逐项可复算、四份哈希相符）由复审方独立复算成立，字面“父退出 0、`gate_passed=true`”未取得（F-01，按 2026-12-20 用户裁定以 r1 加隔离重放收口，不得写作一次全绿）。F-02（低）：r2 曾启动并在 `ace-av` 发现阶段被中止，0 执行、无终态，不构成第二轮证据，残余 `v05/run-r2/` 随材料目录删除。F-03（低）：D-1372-01 关闭记录链接指向归档路径，merge 须实际归档。F-04（信息）：`check_identity` 按 `:` 切分依赖段数，现有 id 无冒号不可达，属 `auto-test-cases` 契约层候选债。规范增量 SD-01 与实测相符；`new_spec_components` 已填。next: merge（T-06）。

**2026-12-20 · stage: merge · PLAN-1421 r1 · outcome: pass（AC-04 部分满足）**。`prepared`：复审基线有效，master 自基面仅多两次计划簿记提交（`docs/plans/`，不在驱动 `checkout_state` 范围），代码、依赖、配置与输入逐字节未变，V-01～V-05 证据按同版复用。`landed`：专树变基到 master `12e7bd5224` 后 `git merge --ff-only`，master `12e7bd5224→a7f6d58990`；`git range-diff` 三提交逐一 `=`：`77d5fa9883→947a9d5f03`（实现）、`3b2b886a1c→a94b36bb82`（闭债）、`0cacf0fb08→a7f6d58990`（复审文档）。`canonical_verified`：SD-01 已在 `docs/specs/auto-test-case/module-selection.md`，无 Design/Roadmap 行受影响；D-1372-01、D-1385-02 分别关闭。`archived`：本文件移入 `docs/plans/archive/`，报告 [plan-1421.md](../../reports/plan-1421.md)。`cleaned`：`lang-1421/{auto-lang,auto-down}` 经 wt-guard clean 后移除，分支 `plan-1421-dev` 已删（was `a7f6d58990`），组目录删除；材料根 `D:/autostack/plan-artifacts/plan-1421/auto-lang/` 对账（本盘唯一输出根，无其他盘符或外部消费根，零 reparse point）后整目录删除，12,994 个文件、约 1.7 GiB，登记表已刷新，无保留 hold。构建中间产物随专树删除。**AC-04 按复审 F-01 记为部分满足**：实质面成立，一次全绿未取得，不写作 `gate_passed=true`。**批次**：计划号 1421 非 10 的倍数，无具名里程碑达成，`cargo t all` 批量回归未到期。

## 10. 待澄清事项

无技术决策待定。若核查发现必须改变公共合同，由固定组负责人先提交范围调整，获批准后再执行相关步骤。
