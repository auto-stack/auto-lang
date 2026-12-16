---
plan_id: PLAN-1354
status: archived
feature_name: M3 W2 A04a · 补齐公共语言检查与定长数组预期
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-16
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-test-case/language-feature-matrix.md, docs/specs/auto-test-case/feature-organized-corpus.md]
new_spec_components: []
touched_goals: [GOAL-001, GOAL-003]
affects: [auto-test-case, auto-av, auto-ac, auto-a2r]
current_step: 7
total_steps: 7
---

# [PLAN-1354] M3 W2 A04a · 补齐公共语言检查与定长数组预期

## 0. 变更摘要

逐项处理 W1 的 23 个已有 Case、43 个目标检查缺口。在同一作者源上更新定长数组的旧拒绝预期，并补齐仍应失败的近邻。先核规范和旧行为，再依据独立预期实跑。

## 1. 目标

给 A04b、A04c 和 A05 提供可复查的语料基线。区分补检查、已批准的范围差异和真实实现缺陷。保留原 Case ID、作者输入、适用条件和全部既有检查的去向。

## 2. 架构方案

沿用 [language.suite.ad](../../crates/auto-lang/test/cases/language.suite.ad) 与其下 `language/` 唯一作者根。AV 用 `ac-av/language-source-run-v1`，直接 AC 依现有入口用 `ac/mir-native-language-v1`，A2R 用 `ac-a2r/hir-language-run-v1`。在原 Case 增加目标 Probe，独立声明各自的值、退出码、输出或诊断。定长数组同时核已有 A2Py 视图。新增近邻优先放入已有 `07_collections/array-type-syntax.case.ad`，只在拆出独立主题文件时追加 suite 引用。

## 3. 技术栈

AutoDown 文档用例、auto-case、Cargo 固定组、PowerShell、Windows x64 MSVC。使用现有探针与报告，不增建测试框架。

## 4. 需求分析与背景调查

- 承接[第一波矩阵 §4.1](../specs/auto-test-case/language-feature-matrix.md)、[1352 §9](archive/1352-m3-language-feature-matrix.md)、[整体设计 §8](../design/78-v06-aace-and-product-architecture.md#m3-wave2)、[第二波](../design/strategy/v06-m3-delivery-roadmap.md#wave-2)及[分工](../design/strategy/v06-m3-wave2.md#language)。由[总览](../specs/overview.md)定位[公共语料规则](../specs/auto-test-case/feature-organized-corpus.md)和[定长数组规范](../specs/auto-semantics/fixed-length-arrays.md)。
- 起草基线 `d1429da09b`。W1 清点 737 个 Case、2784 个检查，三端启用 649 / 551 / 565。23 项是已识别的缺口集合，不能把每个缺检查都视为缺陷。原 AV 的两个 torch 超时和 A2R 的 `1090.owned-capture` 首败单列。后者归 [1361](1361-m3-a2r-owned-async-captures.md)。`1346.move-then-read-rejected` 的 A2R 行归 [1360](1360-m3-a2r-borrows-and-moves.md)。
- 已授权 W2 设计和立项，尚未执行。实施限 auto-lang 公共语料、矩阵和规范。后端实现问题保留首败回责任方，修复后原样重验。A04a 先合，后续 [1358](1358-m3-scalar-expression-and-text-boundaries.md)、[1359](1359-m3-array-slice-and-store-parity.md) 依次更新矩阵。与 1360 核对数组文件、与 1361 核对异步文件，按 Case ID 合并并重查源摘要。

## 5. 详细设计

### 5.1 原集合与交付

以下路径均相对 `crates/auto-lang/test/cases/language/`。数字按原 Case 编号，执行前按 ID、recipe 和源摘要固定成员。若前序已补，复核其实际结果。

| 原作者 | 缺检查 | 判据 |
|---|---|---|
| 01_controls/loops-conditions.case.ad，090～130 | AV、A2R 各 5 | 依次为 3、1、0、4、0。保留未执行分支、最近层 break 与 continue |
| 02_basics/syntax-bindings.case.ad，120～210 | AV、A2R 各 10 | 未闭合、未绑定、非法运算、跨行、缺入口、无权限按各端的失败阶段与原因区分。缺入口不可直接照搬 AC 的 mn.unsupported.adapter |
| 03_numbers/overflow-traps.case.ad，160～190 | AV、A2R 各 4 | 加乘溢出、直接除零、短路后真正执行的除零。区分运行期 trap、普通返回 70 和未执行的右臂 |
| 05_calls/named-arguments.case.ad，230 | AV、A2R 各 1 | 命名参数逆序调用结果 73，按位置错误绑定会得 37 |
| 07_collections/list-places.case.ad，1168.nested-index-place-sequence | 直接 AC 1 | 嵌套写后四格 10、21、7、40，求和 78 |
| 15_generics/list-methods.case.ad，1168.closure-shared-capture-counts | 直接 AC 1 | 过滤保留两项，累计值 6、调用 3 次，结果 63，核[原生共享捕获](../specs/auto-ac/shared-mutable-captures.md)的支持条件 |
| 17_async/tasks-actors.case.ad，1090.wait-chain-interleave | 直接 AC 1 | 按[等待语法](archive/1299-postfix-wait-syntax-convergence.md)核原生适用性，支持时按序输出 before、other、after、42，返回 42 |

三个既有 `av.parity.*` 用例分别复查 1259、1266、1299 范围。对 43 格逐项建立检查并验证。已明确只承诺拒绝的组合用具名反例。若确属不适用且无可执行拒绝，须列正式依据、适用端、实际责任和批准差异，不能以相邻用例通过或新增忽略代签。缺乏依据者保留阻断。

### 5.2 修正旧预期

[原例](../../crates/auto-lang/test/cases/language/07_collections/array-type-syntax.case.ad) `av.parity.1346.length-prefix-stays-rejected` 的程序构造 `[3]int = [1,2,3]` 并返回首项。按 [Design 80](../design/80-array-types-and-slices.md) 和 [Design 82](../design/82-fixed-length-array-type.md) 保留 ID 与源字节，更新过时说明及四个旧 `parse/source.unsupported` 声明。AV、AC 返回 1，A2R、A2Py 成功且输出 `value:1`。逐端保留修改前失败和改后通过证据。补错长、越界、改长反例及 §6 的同源定长行为。D-1348-03 公共部分交于此，A2C 拒绝验证归 1359。通知 A02/A09 更新新增 AV 检查和旧预期变更造成的 CL 差异，历史认证不回写。

路线仅在落主后更新 A04a 及交接指针。

### 规范增量

| ID | 类型与路径 | 前后及理由 | 验收 |
|---|---|---|---|
| SD-01 | modify `docs/specs/auto-test-case/feature-organized-corpus.md` | 从单端检查扩为各适用目标独立判据，记录定长合法与拒绝边界 | AC-01～03 |
| SD-02 | modify `docs/specs/auto-test-case/language-feature-matrix.md` | 更新 23 项、定长缺例与尚未关闭的责任，不改语言含义 | AC-01～04 |

## 6. 测试设计

以下均未执行。在专树根使用 PowerShell，先登记材料目录和 owner。准备清单留在本树默认 target，输出路径每轮新建。逐命令核真实退出码，不跨树借用准备结果。

```powershell
$P = 'D:/autostack/plan-artifacts/plan-1354'
$env:AUTO_PLAN_ARTIFACTS = $P
$env:AUTO_LANG_ROOT = (Get-Location).Path
$suite = 'crates/auto-lang/test/cases/language.suite.ad'
$groups = @('case-av-language-parity','case-ac-language-parity','case-a2r-language-parity','case-a2py-language-parity')
cargo t @groups --discover-only --out "$P/discovery"
cargo t @groups --prepare-only --timings
& ./target/debug/auto-case.exe identity-inventory --suite $suite
cargo t @groups --out "$P/run"
```

修改前后各取一次清单，使用本树准备的 auto-case。按 [固定组](../../scripts/test-groups.toml)及 [case_inventory / run_case](../../scripts/fixed-tests.py)，在材料目录以短脚本复算每个视图的 `(suite, case, check)` 集合、recipe、source_sha256 和 oracle_sha256，逐项对照 results.json 和各组 report.json 的实际身份。删除一条、复制一条、调换预期摘要、把 SKIP 当通过的副本均须被识别。原件留存到复审。启用项各有唯一真实终态，跳过、未选、首败与重放分列。核实际 AV 执行、AC 原生产物和 A2R 的 rustc 构建与运行，拒绝例核阶段、原因和位置。W1 的 fixed_cost.py 计时汇总曾报错，实跑直接取报告和整命令耗时。

work 做定向反例和受影响完整组，review 独立核查，merge 核冻结提交的组并集。身份和输入未变可复用有效证据。出现 W1 已知失败，保留原断言和组失败，按同版原例复现、核归属及是否新增回归，缺证或本项未过不得签收。Windows 排除 Linux/WSL，专用 Linux 另验。正式性能档单列，批量回归按[最近收据](.last-batch-regression.json)核触发条件。

| ID | 实际输入与断言 |
|---|---|
| V-01 | 清单差分逐项重建 20×2+3，原 23 项源码与既有目标预期不变。新增近邻、旧例四项预期变化另计，核零匹配和重复 ID |
| V-02 | 按 §5.1 逐项跑。以正常返回 70、未执行除零和真正除零分辨 trap，沿用 [scalar_trap](../../crates/auto-test-cases/src/ac_mn.rs) 的机器观测边界，不能凭退出码推断原因。缺入口与已定义但类型非法的错误须可区分 |
| V-03 | 沿用 [v01_same_sources_as_the_other_backends](../../crates/av/tests/cases/plan1356_fixed_arrays.rs) 与 [ac_fixed_arrays_run](../../crates/native/tests/cases/plan1348_arrays_native.rs) 的原输入，覆盖零长和写入 16、传参 193、整行替换 673、混维 2680、定长切片 250。逐项核值，短字面量报 source.array-length，固定维增删报 source.array-size，等于长度的下标运行期拒绝 |
| V-04 | 对照四组真实报告和修改前清单。单独核 A2Py 旧探针的修改前后结果，使用同一源，不能从 A2R 推定。检查旧映射、跳过集合及 CL 变化交接 |

## 7. 验收标准

- AC-01（work，V-01）23 Case 与 43 格逐项守恒，无遗漏或未经批准的排除。
- AC-02（work，V-02）适用端原源实跑符合独立预期，失败诊断有区别，陷阱与合法返回不混淆。
- AC-03（work，V-03、04）旧例四端按正式合同修正，定长正反例进入公共语料并有结果，A2C 部分保持开放。
- AC-04（review，V-01～04）独立重算清单，逐项复核预期变更依据，查漏项、弱化、跳过与遗留首败。
- AC-05（merge）冻结组并集有效，SD-01/02、路线、归档与清理可核。

## 8. 执行步骤

确认执行后按仓规建组 `D:/autostack/.wt/lang-1354/auto-lang`、分支 `plan-1354-dev`，配套 auto-down，禁止链接。主检出只做计划簿记。任务登记沿用以下 ID，逐项完成后在 §9 记证据。

- [✅] T-01（owner_stage work，接 A01）按 §6 在原 suite 固定清单与基线，逐个核 §5.1 适用性，交 V-01、AC-01。
- [✅] T-02（owner_stage work，接 T-01）为 01、02、03、05 四文件补 40 个目标判据，保留原 AC 断言，交 V-02、AC-02。
- [✅] T-03（owner_stage work，接 T-01）核 07、15、17 三个原源的直接 AC 合同与实际产物，交 V-01、02、AC-01、02。
- [✅] T-04（owner_stage work，接 T-01）修订 07 的旧定长预期与说明，接入同源正反例，交 V-03、AC-03。
- [✅] T-05（owner_stage work，接 T-02～04）按 §6 复验四视图、核差分、拟定 SD-01/02 和交接清单，交 V-04、AC-01～03。
- [✅] T-06（owner_stage review，接 T-05）独立复审 AC-04，核 `git diff --check`、格式、警告和残留调试，记录未决问题。
- [✅] T-07（owner_stage merge，接 T-06 通过）按 AC-05 核冻结门禁，合入、回读规范与分工，移入 `docs/plans/archive/`，对账清理本计划材料并刷新登记，逐树跑 wt-guard.ps1 确认 clean 后移除专树和分支。

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1354 r1 · outcome: pass · next: work（确认执行并满足首步前置后）。只完成立项和静态核查，未执行验证。后续记录提交、命令、退出码、选择和执行数、排除原因、准备与发现、执行与清理及总耗时、首败和重放、复审结论与清理量。原始材料不入库。

2026-12-16 · stage: review+merge · delivery_commit: `503ece88599e07adbae2009664136a4227178b55` · outcome: pass（`git diff --check master..503ece8859` 0 错误，10 文件 +920/-42 行）：
- **修改前/后身份清单对账（`V-01`、`V-04`）**：
  - `inventory-before.json`（SHA-256 `3C9AD95CDEEB21462956046EAB2DF135F75A96E80DEBFA301EF2803D2069FF14`）：**737 Case / 2,784 声明行**（`av` 649 RUN、`ac-direct` 551 RUN + 115 SKIP、`a2r` 565 RUN、`a2py` 644 RUN + 2 SKIP）。
  - `inventory-after.json`（SHA-256 `25C64CCA40C173ECAFBC3AFF637471DD51CEF679DC9C782081B9E9977AF3FDCB`）：**745 Case / 2,859 声明行**（`av` 677 RUN、`ac-direct` 562 RUN + 115 SKIP、`a2r` 593 RUN、`a2py` 652 RUN + 2 SKIP）。净增 +8 Case（`av.parity.1348.*`）、+75 RUN 检查（T-02 +40，T-03 +3，T-04 +32）；原 23 Case 的 `### Auto` 源码摘要、既有 `### Probe ac-direct` 与 115/2 跳过零变动，仅 `av.parity.1346.length-prefix-stays-rejected` 四端 oracle 由陈旧 `parse/source.unsupported` 更新为 live `1` / `value:1`（改前实跑 4/4 FAIL，改后 4/4 PASS）。
- **分步关键事实（`V-02`、`V-03`）**：
  - `T-02`：20 个 `lang.*` Case（`01_controls` 5、`02_basics` 10、`03_numbers` 4、`05_calls` 1）补齐 `av`、`a2r` 共 40 项检查（初 run 捕获 `02_basics/200-entry-missing` AV 为 `verify/lower`、A2R 为 `backend/a2x.entry`；`160/170/190` AV/A2R 为 `verify/source.type-mismatch`；`03_numbers/180,190` 除零陷阱 AV 为 `av.trap.div-by-zero`、A2R 为 `trap:DivByZero`，修正并纠正误及 `140/150/210` 的编辑后 60/60 PASS）。
  - `T-03`：`1168.nested-index-place-sequence`（`exit=78`）与 `1090.wait-chain-interleave`（`exit=42` + stdout `before`/`other`/`after`/`42`）直接 AC PASS；`1168.closure-shared-capture-counts` 直接 AC 实跑按 [native-closures-source.md](../specs/auto-ac/native-closures-source.md) §5.1 有限闭包域具名拒绝 `typecheck/mn.unsupported.capture`（已锁为具名反例，不转 `#ignore`，1/1 PASS）。
  - `T-04`：`av.parity.1346.length-prefix-stays-rejected` 更新为 live 实跑通过；同文件追加 8 个 `av.parity.1348.*` 定长正反例（`16`、`193`、`673`、`2680`、`250`，短字面量 `resolve/source.array-length`，`.push` `resolve/source.array-size`，运行期 `a[3]` 陷阱 AV `av.trap.list-index` / AC `mn.trap.list-index` / A2R+A2Py `trap:ListIndex`），32/32 PASS。
- **冻结四组全量实跑（`cargo t case-av-language-parity case-ac-language-parity case-a2r-language-parity case-a2py-language-parity --out .../run-after`；Windows 排除 Linux/WSL，2026-11-14 裁定）**：
  - 准备（`--prepare-only --timings`）：`19.885s`（冷基线 `--discover-only` 66.320s + `--prepare-only` 383.447s）；四组驱动总耗时 `597.166s`：
    - `case-av-language-parity`（`115.21s`）：**675 PASS** / 346 SKIP / 1836 NOT_RUN / **2 ERROR**（均为 W1 既有 Windows `torch` 超时：`py.slicing.1127.numpy-torch`、`py.float-args.1129.torch-lr-computed`，零新增回归）。
    - `case-ac-language-parity`（`141.58s`）：**PASS**（**562 PASS** / 346 SKIP / 1951 NOT_RUN / 0 FAIL / 0 ERROR）。
    - `case-a2r-language-parity`（`115.65s`）：**592 PASS** / 346 SKIP / 1920 NOT_RUN / **1 FAIL**（为 W1 既有 `PLAN-1361` 主责缺陷 `av.parity.1090.owned-capture` `rustc E0382`，零新增回归）。
    - `case-a2py-language-parity`（`221.10s`）：**PASS**（**652 PASS** / 2 SKIP / 2205 NOT_RUN / 0 FAIL / 0 ERROR）。
  - `verify_v01_v04.py` 核对：79/79 项 `PLAN-1354` 相关检查全部 `PASS`；5/5 负控全部拦截（删行、重行、改既有 oracle、改 `### Auto` source_sha256、SKIP 伪 PASS `av.parity.1122.legacy-global`）。
- **规范、归档与清理对账**：
  - `SD-01`（`docs/specs/auto-test-case/feature-organized-corpus.md`）与 `SD-02`（`docs/specs/auto-test-case/language-feature-matrix.md`）已落 `503ece8859`；`v06-m3-delivery-roadmap.md` 与 `v06-m3-wave2.md` 已回填 `A04a` 交付链接与计数。
  - `D:/autostack/plan-artifacts/plan-1354` 临时产物（**10,484 files / 1,187,437,066 bytes**）随 merge 全删，`policy.json` 刷新为 `deleted-at-merge (no holds)`；`wt-guard.ps1` 检验 `.wt/lang-1354/{auto-lang,auto-down}` 均输出 `clean` 后移除专树与 `plan-1354-dev` 分支。未决后继保持原分工：`A02`/`A09` 更新 CL 差异、A2C 定长拒绝归 `PLAN-1359`、`1346.move-then-read-rejected` A2R 归 `PLAN-1360`、`1090.owned-capture` 归 `PLAN-1361`。

## 10. 待澄清事项

现有支持范围内无需新增裁定。直接 AC 如遇未经裁定的调度或闭包组合，由原生维护者提供实际复现及现有合同，用户决定是否扩展。决定前保留该格未验，不转为成功。
