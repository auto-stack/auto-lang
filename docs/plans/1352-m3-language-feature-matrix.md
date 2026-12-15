---
plan_id: PLAN-1352
status: drafting
feature_name: M3 W1 A01 语言特性与三端覆盖矩阵
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-16
plan_revision: 1
supersedes_spec_components: []
new_spec_components: [docs/specs/auto-test-case/language-feature-matrix.md]
touched_goals: [GOAL-001, GOAL-003]
affects: [auto-test-case, auto-av, auto-ac, auto-a2r, ace-migration]
current_step: 0
total_steps: 7
---

# [PLAN-1352] M3 W1 A01 · 语言特性与三端覆盖矩阵

## 0. 变更摘要

Q1 正式结束、基线落主且本计划获准执行后，在同一冻结提交清点公共语料，实跑 AV、直接 AC、A2R，按规范条款交付 16 个领域的覆盖矩阵。每项缺口给出复现入口、责任方及关闭判据。当前仅起草，未执行。

## 1. 目标

让后续计划能查到每条语义由谁承诺、哪些程序真正验证了它、尚缺哪个场景或后端。分开登记公共语料、Rust 测试、宿主和产品证据。A01 负责确定现状，新增语言用例、修改实现、扩大支持范围和 M3 联合签收由后续计划承担。

## 2. 架构方案

拟建 `docs/specs/auto-test-case/language-feature-matrix.md`，以稳定的规则编号连接现行规范、既有测试入口和待补行为。沿用原 suite、固定组、测试报告和债务台账。矩阵保留规则、可重建的映射、适用边界和验证方法，某次运行的版本、数字及结果写入本计划 §9。后续计划改变规则或补齐用例时同步更新对应行，无需新建注册表、扫描器或测试入口。

## 3. 技术栈

Windows x64 MSVC、PowerShell、AutoDown、Rust、`auto-case`、`cargo t`。使用现有 JSON 清单与报告对账。Linux 交专用目标环境，Windows 不执行 Linux 或 WSL 用例，不将平台排除计作通过。

## 4. 需求分析与背景调查

- 依据[版本路线 M3-A](../roadmap-v0.6.md#m3-a-coverage)、[Design 78 §7](../design/78-v06-aace-and-product-architecture.md#m3-aunix)及[第一波](../design/strategy/v06-m3-delivery-roadmap.md#wave-1)。由[全局概览](../specs/overview.md)定位模块，以[公共语料](../specs/auto-test-case/feature-organized-corpus.md)、[AV](../specs/auto-av/language-parity.md)、[直接 AC](../specs/auto-ac/language-native-lane.md)、[A2R](../specs/auto-a2r/ordinary-language-and-stdlib.md)与[三端共同承诺](../specs/ace-migration/m2-three-backend-parity.md)核适用范围。
- 起草时主线 `41620c32d0`。[language.suite.ad](../../crates/auto-lang/test/cases/language.suite.ad) 静态清点 23 类、46 份作者文件、737 个不同 Case ID。相对 [1337 §9](archive/1337-m2-test-discovery-and-regression-closure.md) 的 716 项，动态数组新增 11 项，切片新增 10 项。定长数组已有 Rust 测试，公共用例另核 D-1348-03。执行时按 Q1 后实际提交重新发现。
- 对照 [1297 文件分流](../specs/ace-migration/legacy-test-triage.md)、[旧 ID 映射](../../crates/auto-lang/test/cases/language/migration/legacy-map.tsv)及[1337 独立复核](../reviews/1337-windows-test-closure.md)。历史 70 项义务须区分权限 2、标准库 54 和退役调用 14。直接 AC 当时保留 67 项 Python 范围排除、34+12 项具名缺口。保留 27 项诊断差异、首次与重复移动的原判据及 [1262](archive/1262-ace-linux-language-modules-globals.md) 的 9 项 A2R 全局边界，逐项核有无新依据。
- 本次授权限于制定计划。执行范围限 auto-lang 文档和既有验证入口，其他仓只读。与 [A02 / 1353](1353-m3-aac-corpus-reconciliation.md) 共享提交、suite 和源身份，AAC 清单冻结及重放归 A02。[A03 / 1338](1338-ace-memory-safety-acceptance.md) 验证 P0/P1 的共享层、AV、直接 AC 与相连宿主，A01 仅引用已取得的结果。

## 5. 详细设计

### 5.1 从条款到用例

先列各领域现行条款，再反查作者文件和测试。下表给出搜索起点，同一条款可引用多份证据，同一 Case 保持唯一作者和 ID。声明缺失、具名拒绝和已有测试未被入口发现分别登记。找不到规范依据时列为待裁定，禁止用当前输出反推正确答案。

| 领域 | language/ 下优先核对的目录编号 | 重点判据 |
|---|---|---|
| 词法、表达式、作用域、基础类型、字符串 | 02、03、04、05 | 字面量与注释保真、遮蔽、求值顺序、位宽和溢出、浮点、Unicode 与空串 |
| 容器、复合类型 | 07、08、09、10 | 嵌套行、切片借用与越界、定长、字段写入、变体与空值 |
| 函数、泛型、闭包 | 05、06、15 | 默认参数、递归、实例约束、捕获、返回类型及逃逸 |
| 控制流、错误处理、异步 | 01、13、14、17 | 分支、展开、生成器关闭、回复推导、取消与停止 |
| 所有权、编译期执行 | 12、16、18 | 字段借用、移动与恢复、展开失败的阶段和来源 |
| 模块与互操作 | 11、19、20 | 导入、全局初始化、平台与提供方边界、回调撤销和释放 |

对 21～23 的组合、领域和标准库用例跨行引用，补查泛型与异步、生成器与 Task、借用与闭包。标准库分别核公开模块和平台实现。每行标明规范路径及节、语义与适用条件、正例、非法近邻、边界或组合、Case ID 与检查名、Rust 测试符号或产品入口、各端独立预期及缺项。允许引用可确定成员的同类用例集合，例外逐项列明。

### 5.2 证据和分派

以 `(suite, case, check)` 连接清单和报告，核 recipe、源码摘要、各自的预期摘要和实际目标。分别统计启用、跳过、未选、缺检查和执行终态。预期拒绝须核阶段及原因。正例核 AV 实际执行、直接 AC 原生产物、A2R 经 rustc 构建后的运行结果。分开比较值、输出、副作用、诊断和资源事件，未观测的性质保持待验。

宿主按消费路径登记，例如 [AGE 会话](../../../auto-ui/crates/age-ace-session/src/age_session_core.rs) 的 `compile_age_package_with_scenario`、[桌面宿主](../../../auto-ui/crates/auto-ui-runtime/src/ui/ace_node_desktop.rs) 及 [AutoMan](../../../auto-man/crates/auto/src/cmd_run.rs)。标明仓与提交、入口、平台、后端、窗口模式、应用产物和业务断言。区分源码可达、历史实跑、同版实跑和缺证。AV 开发、A2R 预编译发布、AC 对照分别列证，窗口首帧或已有 ELF 不能证明业务执行。

按公共语料缺例、全工程缺测、实现缺陷、规范待裁定、批准的范围差异分类。记录 ID、重现输入、预期与实测、责任仓、受影响消费者和关闭条件。核对[已知债务](KNOWN-DEBT-AND-RISKS.md)，优先交接 D-1346-03/04、模块全局与异步。A04 接基础与数组，A05 接 A2R 所有权，A06 接泛型、闭包与编译期，A07 接模块和库，A08 接异步及 FFI，A09 复核三端剩余差异。涉及 M2 原承诺的回原责任方。禁止以新增跳过、改预期或缩小范围解决失败。

路线更新仅在落主后回填 W1 的 A01 状态、矩阵链接与后续分工。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | add | `docs/specs/auto-test-case/language-feature-matrix.md` | 现按作者类别和后端分别查找，新增从 16 域规范条款到同源检查、宿主入口、边界与维护方式的映射 | 让后续修复能重建原判据，不改变语言和测试语义 | AC-01～04 |

## 6. 测试设计

以下均未执行。专树中令 `$P` 为已登记的 `D:/autostack/plan-artifacts/plan-1352`，每次输出使用其中全新子路径。准备留在专树默认 target。逐条核退出码和内部结果，发现不计执行。

```powershell
$suite = 'crates/auto-lang/test/cases/language.suite.ad'
$groups = @('case-av-language-parity','case-ac-language-parity','case-a2r-language-parity')
cargo t @groups --discover-only --out "$P/discovery"
cargo t @groups --prepare-only --timings
& ./target/debug/auto-case.exe identity-inventory --suite $suite
cargo t @groups --timings --out "$P/run"
```

若准备清单指定其他父程序，以其中 `AUTO_FIXED_CASE_PARENT` 为准。三组在 [test-groups.toml](../../scripts/test-groups.toml) 均为 `all = false`，须显式选择。工作阶段做发现、定向核查及三组基线，复审独立核结果，合并阶段负责冻结提交上的三组并集。身份、输入、工具、配置和平台未变时复用有效实跑，变化后重验受影响项。批量回归另按[最近收据](.last-batch-regression.json)核触发条件。

| 检查 | 输入与路径 | 区分性判据 |
|---|---|---|
| V-01 | [suite_identity_inventory](../../crates/auto-test-cases/src/inventory.rs) 对照 suite、作者文件和旧映射 | 文件、Case、检查分别去重，增删改和旧义务均有解释。无探针的历史行查原分流依据 |
| V-02 | [case_inventory / run_case](../../scripts/fixed-tests.py) 对照 results.json 与逐组 report.json | 启用检查各有唯一终态，实际 source、oracle 与所选目标匹配。核首败与重放、工具或环境错误，禁止拿准备成功或父退出码代替 |
| V-03 | [borrows-moves.case.ad](../../crates/auto-lang/test/cases/language/12_ownership/borrows-moves.case.ad) 的 av.parity.1086.mut-reborrow 与 av.parity.1086.use-after-move | 前者 AV/AC 退出 42，A2R 退出 0 且输出 value:42。后者 AV/AC 在 verify 报 mir.use-after-move，A2R 在 backend 报 a2x.unsupported-expr 且含 use-after-move |
| V-04 | [1346 A2R 对照](../../crates/a2x-worker/tests/cases/plan1346_dynamic_array_a2r.rs) 的两个 twin_agrees 测试，另查 §5.2 宿主调用 | 两种拼写相符仍可能都错误。对照合法移动与移动后读取，核编译、运行或预期拒绝是否真正观测。未实跑的 Rust、宿主或 Linux 路径独立标明 |
| V-05 | 按 [FC-01～09](../design/testing/ace-feature-organized-autodown-corpus.md) 在暂存区对报告副本逐次删行、复制行、错换 oracle 摘要、将跳过行算入通过 | 用同一对账过程确认原件可对应、变造项均可定位并拒绝计入，不能篡改正式输入或凭静态完整性判语义正确 |

## 7. 验收标准

- AC-01（work，V-01）16 域逐项有条款、证据或明确空缺。所有作者文件和 Case 有去向，历史差异可追溯。
- AC-02（work，V-02、V-03）三组在同一冻结提交实际执行，逐项核对结果和身份，列出准备、发现、运行、清理及整命令耗时和计数。缺失必验结果、工具失败、未解释差异不能交接。
- AC-03（work，V-03、V-04）公共语料、专项测试和宿主证明的性质分别列明，所有缺口有负责人及复验方法。已复现的产品缺陷保留失败状态交修，不能据此宣称 M3 通过。
- AC-04（review，V-01～05）独立复算三组，回查每域条款与样例、所有例外和反控，确认无漏项、未经批准的延期、规避性改动或重复计数。
- AC-05（merge，V-01～05）冻结并集核验有效，未解决的门禁失败按原责任修复复验。SD-01、交接和归档可回读，清理完成。

## 8. 执行步骤

开工后使用 `D:/autostack/.wt/lang-1352/auto-lang`、`plan-1352-dev`，按仓规配套 auto-down，禁止链接。计划簿记留主检出，任务跟踪沿用以下 ID。验证材料统一登记 owner、用途、路径和在途状态。

- [ ] T-01（owner_stage work，依赖 Q1 结束和执行确认）核主线与 Q1 交接、依赖锁、工具和 §4 语料差异，在专树按 §6 做发现与身份清点，交 V-01、AC-01。
- [ ] T-02（owner_stage work，依赖 T-01）按 §5.1 拟定 SD-01 新文件，在 16 域逐条关联规范、旧行为、正反例和消费者，交 V-01、AC-01。
- [ ] T-03（owner_stage work，依赖 T-01）按 §6 准备并实跑三个固定组，核 [run_case](../../scripts/fixed-tests.py) 的选择和终态，交 V-02、V-03、AC-02。
- [ ] T-04（owner_stage work，依赖 T-02、T-03）按 §5.2 回查真实宿主与 Rust 入口，执行 V-04、V-05，定稿 SD-01，§9 逐项分派并交 AC-03。
- [ ] T-05（owner_stage review，依赖 T-04）独立核 V-01～05、SD-01、债务与原断言，检查文档链接、`git diff --check`、警告及调试残留，记录 AC-04 结论。
- [ ] T-06（owner_stage merge，依赖 T-05 通过）核 §6 冻结并集与批量触发，落主后回读 SD-01、W1 和交接，归档至 `docs/plans/archive/`，核 AC-05 交付部分。
- [ ] T-07（owner_stage merge，依赖 T-06）摘要折入 §9，核对全部输出、删除计划材料并刷新登记，逐树先跑 `pwsh -NoProfile -File D:/autostack/wt-guard.ps1 <实际树路径>`，仅 clean 后移除本计划专树及分支，核 AC-05 收尾。

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1352 r1 · outcome: pass · next: work（Q1 正式结束且确认执行后）。仅完成起草和静态核查。执行时补录冻结身份、命令、退出码、计数与耗时、首败和重放、逐项缺口及关闭条件。独立复审、合并和清理均未进行。

## 10. 待澄清事项

当前无须新增语言裁定。若规范与实测冲突，由对应语言或宿主维护方核对原条款和独立预期。扩大支持范围须经用户裁定，决定前保留原边界，相关行不得标为通过。
