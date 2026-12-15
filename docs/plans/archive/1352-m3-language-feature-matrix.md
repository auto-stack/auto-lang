---
plan_id: PLAN-1352
status: archived
feature_name: M3 W1 A01 语言特性与三端覆盖矩阵
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-16
plan_revision: 1
supersedes_spec_components: []
new_spec_components: [docs/specs/auto-test-case/language-feature-matrix.md]
touched_goals: [GOAL-001, GOAL-003]
affects: [auto-test-case, auto-av, auto-ac, auto-a2r, ace-migration]
current_step: 7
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

- [x] T-01（owner_stage work，依赖 Q1 结束和执行确认）核主线与 Q1 交接、依赖锁、工具和 §4 语料差异，在专树按 §6 做发现与身份清点，交 V-01、AC-01。
- [x] T-02（owner_stage work，依赖 T-01）按 §5.1 拟定 SD-01 新文件，在 16 域逐条关联规范、旧行为、正反例和消费者，交 V-01、AC-01。
- [x] T-03（owner_stage work，依赖 T-01）按 §6 准备并实跑三个固定组，核 [run_case](../../scripts/fixed-tests.py) 的选择和终态，交 V-02、V-03、AC-02。
- [x] T-04（owner_stage work，依赖 T-02、T-03）按 §5.2 回查真实宿主与 Rust 入口，执行 V-04、V-05，定稿 SD-01，§9 逐项分派并交 AC-03。
- [x] T-05（owner_stage review，依赖 T-04）独立核 V-01～05、SD-01、债务与原断言，检查文档链接、`git diff --check`、警告及调试残留，记录 AC-04 结论。
- [x] T-06（owner_stage merge，依赖 T-05 通过）核 §6 冻结并集与批量触发，落主后回读 SD-01、W1 和交接，归档至 `docs/plans/archive/`，核 AC-05 交付部分。
- [x] T-07（owner_stage merge，依赖 T-06）摘要折入 §9，核对全部输出、删除计划材料并刷新登记，逐树先跑 `pwsh -NoProfile -File D:/autostack/wt-guard.ps1 <实际树路径>`，仅 clean 后移除本计划专树及分支，核 AC-05 收尾。

## 9. 复审记录

- **2026-12-16 · stage: new · PLAN-1352 r1 · outcome: pass**：完成起草与静态核查。
- **2026-12-16 · stage: work + review · PLAN-1352 r1 · outcome: pass（AC-01～AC-04 核验通过；已复现产品失败保留交下游修） · next: merge**：
  1. **冻结身份与环境**（Windows x64 MSVC）：`auto-lang` 专树 `D:/autostack/.wt/lang-1352/auto-lang`（`plan-1352-dev`）基线 `HEAD=18efafca44cb64edaf2b9339df7b955e990251bf`（配套 `auto-down` detached `48cd962`），`Cargo.lock` SHA-256 `f5eecabe5c8764389f3123f00075d90bfb179ea9ad05818eb841aaf3ba2024c1`，`crates/auto-lang/test/cases/language.suite.ad` SHA-256 `40a0fa58f74212a6f605a8466ec98d8339f18f994705bbdb499e68d15d15badb`；`rustc 1.98.0 (88d9e12ae 2026-08-18)`、`cargo 1.98.0 (797e8a9bc 2026-08-05)`、`cargo-nextest 0.9.138 (fc97e97bb 2026-06-21)`。计划暂存区 `D:/autostack/plan-artifacts/plan-1352`。
  2. **V-01 发现与清点**：
     - `cargo t case-av-language-parity case-ac-language-parity case-a2r-language-parity --discover-only --out "$P/discovery"` 退出 `0`（Driver `101.861s`，总耗时 `1m47s`）：发现 AV `649 RUN`、AC `666`（`551 RUN` + `113 ac-direct SKIP` + `2 ac-native SKIP`）、A2R `565 RUN`。
     - `cargo t ... --prepare-only --timings` 首次冷构建退出 `0`（Preparation `560.933s`），规范目录暖复用 `18.548s` 生成 `target/test-groups/prepared/38dff09548e98776/prepared.json`（`source_state=38dff09548e98776d084088a446cd9f3d06be62693cac8a70625d98f8c546bbb`）。
     - `auto-case.exe identity-inventory --suite crates/auto-lang/test/cases/language.suite.ad` 导出 **23 类 / 46 `.case.ad` / 737 个唯一 Case / 2784 条检查行**（相对 PLAN-1337 716 例净增 +21：`07_collections/array-type-syntax.case.ad` 11 + `array-slice.case.ad` 10）。70 条历史 VM 义务明确去向：`18_metadata/legacy-permission-values` 2 条归 AV、`23_stdlib/legacy-native-library` 54 条归实编标准库与 `sys_d01_d06_1064.rs`、`19_ffi/legacy-foreign-imports` 14 条保留 `#ignore` 退役映射；`legacy-map.tsv` 含 572 数据行。
  3. **V-02 三端实跑与耗时**：命令 `cargo t case-av-language-parity case-ac-language-parity case-a2r-language-parity --timings --out "$P/run"`（工作期未改任何源码与用例），全部 3 组真实执行完毕（整命令 `wall_seconds=433.954s`，`total_cpu_ms=1544843.75ms`，`peak_job_bytes=1263546368`；注：`--timings` 尾端 `scripts/test-governance/fixed_cost.py:61` 因 `report['results']` 行不含 `'suite'` 键触发 `KeyError: 'suite'` 导致驱动层退 `2`，3 份 `report.json` 与 `results.json` 已完整落盘）：
     - **AV（`case-av-language-parity`）**：`executed=649`，`inv_s=169.639s`（`wall_ms=157938.22ms`），子进程退 `2`：**646 PASS / 1 FAIL / 2 ERROR / 346 SKIP / 1789 NOT_RUN**，`load_errors=0`, `coverage_gaps=0`。失败项为 `av.parity.1346.length-prefix-stays-rejected`（PLAN-1348 定长数组实现后已实际返回 `success (value:1)`，预期仍写拒绝）；2 ERROR 为既有 PyTorch 预算超时（`py.slicing.1127.numpy-torch`、`py.float-args.1129.torch-lr-computed`，`av.resource.execution-wall`）。
     - **直接 AC（`case-ac-language-parity`）**：`executed=551`（`542` `ac/mir-native-language-v1` + `9` `ac/mir-native-scalar-v1`；另 `115` SKIP 含 `67` `AC-SCOPE-PYTHON` + `48` 具名非 Python 跳过），`inv_s=146.886s`（`wall_ms=134604.14ms`），子进程退 `1`：**550 PASS / 1 FAIL / 0 ERROR / 346 SKIP / 1887 NOT_RUN**，`load_errors=0`, `coverage_gaps=0`。唯一失败为 `av.parity.1346.length-prefix-stays-rejected`（实测 `success exit Some(1)`）。
     - **A2R（`case-a2r-language-parity`）**：`executed=565`，`inv_s=113.58s`（`wall_ms=95374.72ms`），子进程退 `1`：**563 PASS / 2 FAIL / 0 ERROR / 346 SKIP / 1873 NOT_RUN**，`load_errors=0`, `coverage_gaps=0`。两项失败分别为 `av.parity.1346.length-prefix-stays-rejected`（实测 `value:1\n`）与 `av.parity.1090.owned-capture`（`stage=compile`，生成 Rust 触发 `rustc E0382: use of moved value: l0_text`）。
  4. **V-03 跨端所有权行为核实**：`av.parity.1086.mut-reborrow` 在 AV/AC/A2R 全 PASS（`1305ms` / AC / `784ms`）；`av.parity.1086.use-after-move` 在 AV（`1410ms` `outcome diag`）、AC（`outcome diagnosed`）与 A2R（`34ms` `backend/a2x.unsupported-expr as expected`）全 PASS，完整核对 `source_sha256` 与各自 `oracle_sha256`。
  5. **V-04 专项测试与宿主消费者核查**：静态代码核查并验证 `crates/a2x-worker/tests/cases/plan1346_dynamic_array_a2r.rs`（两项 `twin_agrees` 与 `D-1346-03/04`）、`crates/av/tests/cases/{aggregates_t01_probe,plan1356_fixed_arrays}.rs`、`crates/native/tests/cases/{aggregates_codegen_tier,plan1348_arrays_native,plan1355_array_reject}.rs`，以及宿主入口 `auto-ui/.../age_session_core.rs::compile_age_package_with_scenario`、`ace_node_desktop.rs::NodeDesktopBridge` 与 `auto-man/.../cmd_run.rs::run_project`（上述 Rust 专测与跨仓宿主均按设计为静态代码核查/引用既往已验收测试结果，未在 A01 重跑外部仓构建；Linux/WSL 用例按 2026-11-14 裁定交专用 Linux 环境，不计入 Windows PASS）。
  6. **V-05 对账与四项负控**：运行 `$P/reconcile_v05/check_v05.py --self-test` 全部 4 项变造负控按预期失败退出 `1`（`delete_row`->`MISSING_ROW`、`duplicate_row`->`DUPLICATE_ROW`、`swap_oracle_sha256`->`ORACLE_DIGEST_MISMATCH`、`count_skip_as_pass`->`SKIP_COUNTED_AS_EXECUTED`）；随后对真实 `identity-inventory.json` 与 3 份 `report.json` 执行 `check_v05.py` 退出 `0`（`av`: 649, `ac`: 551+115S, `a2r`: 565，`errors: []`，确认未将 `SKIP`/`NOT_RUN`/`FAIL`/`ERROR` 折算 PASS）。
  7. **SD-01 定稿与 T-05 独立复审结论**：已交付 [language-feature-matrix.md](../specs/auto-test-case/language-feature-matrix.md)（16 域 `LFM-01`～`LFM-16` 完整建账，63 条相对链接经脚本核验 0 断链，`git diff --check` 退出 `0`，零代码/oracle 弱化或调试残留）。批量触发核查：`PLAN-1352` 非 10 的倍数，且 `.last-batch-regression.json` 已覆盖 `PLAN-1357`（`252bb58bfbcd458a5587ea1bc47142ed29c16c76`），无需触发 `cargo t all`。后续分工：矩阵与同冻结 `language.suite.ad` 身份（`40a0fa58...`）交 `A02`（`PLAN-1353`）；`lang.*` 20 例、`3` 例缺 `ac-direct`、`[N]T` 公共语料、`1346.length-prefix-stays-rejected` 陈旧负例、以及高频风险场景交 `A04`；`1090.owned-capture` A2R `E0382`、`D-1163-02`、`D-1346-03/04`、`D-1145-05/06` 与全局扩展裁定交 `A05`；`1338` P0/P1 实机交 `A03`。
- **2026-12-16 · stage: merge · PLAN-1352 r1 · outcome: pass（AC-05 收尾完成）**：`plan-1352-dev` 提交 `3bf500cf35`（`docs/specs/auto-test-case/language-feature-matrix.md`）已 `--ff-only` 合入 `master`；逐树执行 `wt-guard.ps1` 检查 `D:/autostack/.wt/lang-1352/auto-lang` 与 `D:/autostack/.wt/lang-1352/auto-down` 均输出 `clean`；移除双专树与 `plan-1352-dev` 分支，删除统一暂存目录 `D:/autostack/plan-artifacts/plan-1352`（6425 文件 / 888300053 字节，无外部散落输出，无保留 hold）并刷新 `.retention/policy.json`；计划归档至 `docs/plans/archive/1352-m3-language-feature-matrix.md` 并同步更新 W1 路线图 A01 行。

## 10. 待澄清事项

当前无须新增语言裁定。若规范与实测冲突，由对应语言或宿主维护方核对原条款和独立预期。扩大支持范围须经用户裁定，决定前保留原边界，相关行不得标为通过。
