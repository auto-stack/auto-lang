---
plan_id: PLAN-1360
status: archived
feature_name: M3 W2 A05a · A2R 嵌套行借用、记录移动与切片诊断
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-16
plan_revision: 1
depends_on: [PLAN-1352, PLAN-1338]
supersedes_spec_components: [docs/specs/auto-a2r/ordinary-language-and-stdlib.md, docs/specs/auto-semantics/array-slices.md, docs/specs/auto-test-case/language-feature-matrix.md]
new_spec_components: []
touched_goals: [GOAL-001, GOAL-003]
affects: [auto-a2r, auto-semantics, auto-test-case]
current_step: 8
total_steps: 8
---

# [PLAN-1360] M3 W2 A05a · A2R 嵌套行借用、记录移动与切片诊断

## 0. 变更摘要

承接 [A01](archive/1352-m3-language-feature-matrix.md)、[A03](archive/1338-ace-memory-safety-acceptance.md) 的所有权判据。在 Rust 转译路径纠正借入行传参失败和资源记录移动后仍可读取的问题，并收敛切片逃逸的连带诊断。本次仅立项，未改实现、测试和规范。确认执行后才建专树。

## 1. 目标

同一逻辑分别用 `[]int`、`List<int>` 编写。合法调用真正编译、运行，嵌套行的持有者仍可用。显式移动资源记录后，读取已失效来源必须在生成有效程序前被拒绝。保留纯标量记录、合法复制、重新赋值和其他独立错误的既有语义。

## 2. 架构方案

普通源 → `compile_language_source` → Checked HIR → `SemanticView::from_checked` → `lower_language_program` → `assemble_language_file_set` → rustc → 实际程序。先核 HIR 的形参模式、表达式投影和根身份，再检查 Rust 调用、别名和释放路径。切片诊断在共享源码解析层处理。直接 AC 和 AV 独立运行同源输入，比较各自约定的结果与拒绝原因。

## 3. 技术栈

Auto、Rust、AutoDown、Windows x64 MSVC、真实 rustc 及 Cargo 固定测试组。Linux 产品对照由 B03、B10 与后续 A09 在专用环境接收。Windows 不执行 Linux 或 WSL 部分。

## 4. 需求分析与背景调查

- 设计与范围见 [Design 78 §8](../design/78-v06-aace-and-product-architecture.md#m3-wave2)、[W2 语言计划](../design/strategy/v06-m3-wave2.md#language)、[全局概览](../specs/overview.md)、[A2R 语言合同](../specs/auto-a2r/ordinary-language-and-stdlib.md)、[切片合同](../specs/auto-semantics/array-slices.md)和[语言矩阵](../specs/auto-test-case/language-feature-matrix.md)。基线 `d1429da09b`，开工核实采用提交、依赖锁和 compiler identity。仅改 auto-lang。
- [现有 Rust 对照](../../crates/a2x-worker/tests/cases/plan1346_dynamic_array_a2r.rs)的 `plan1346_a2r_borrowed_row_to_list_parameter_twin_agrees` 允许两份代码同时编译失败。D-1346-03 记录错误嵌套引用。另一个 `plan1346_a2r_moved_record_with_list_field_twin_agrees` 锁住已知错误输出 `value:4`，D-1346-04。两项都要保留原输入和旧结果，新增正确性断言。
- [070 公共反例](../../crates/auto-lang/test/cases/language/07_collections/array-type-syntax.case.ad) 已有 AV 和直接 AC 预期，缺 A2R。对照 [1086 所有权](../../crates/auto-lang/test/cases/language/12_ownership/borrows-moves.case.ad) 及 [1337 原判据](archive/1337-m2-test-discovery-and-regression-closure.md)，不能把资源记录和纯标量的 620/630 混同。
- [D-1347-04](KNOWN-DEBT-AND-RISKS.md) 的首个切片逃逸诊断后又产生一条依赖错误。共享路径涉及 `crates/core/src/source/resolve.rs`，先与 [1359](1359-m3-array-slice-and-store-parity.md) 对齐写入顺序。切片迭代、字面量推导和恢复由 1359 负责。
- [1354](1354-m3-public-case-and-array-oracles.md) 先改同一份数组作者文件中的旧定长预期，A05a 接收其已合入版本。[1361](1361-m3-a2r-owned-async-captures.md) 负责异步捕获，先复现后接本计划稳定的所有权接口。并行调查不交叉写共享文件。

## 5. 详细设计

### 5.1 边界与失败处理

1. 从 `total(a[0])` 追到 `crates/a2x-rust/src/lower_coll.rs` 中形参构造、`borrow_list_locals`、`alias_list_local`、实参列表及索引表达式。核对实际发生的路径，区分已有借入值、可借位置和临时拥有值。实参只求值一次，不能对借入引用再取一个错误层级的可变引用，也不能用无条件复制或扩大可写权限解决。保留原持有者的清理责任。
2. 对 `sink(r.move)` 追踪语义形参、`hir::ExprKind::Move`、`moved_locals`、字段读和恢复赋值。显式消耗拥有资源的根必须让后续投影读取失效。禁止误杀现有按值可复制的参数，不能将所有记录当作 move-only。合法重新初始化按路径恢复。核分支及提前返回，禁止为某个形参名或 Case ID 特判。
3. 在 `resolve.rs` 检查切片逃逸的失败传播，保留 `source.slice-escape`、原文件与位置，仅抑制由该无效绑定派生的次生错误。另一条不相关的实错仍须报告。不能在展示层全局截断诊断。
4. 共同检查合法路径的结果、可见副作用、释放与源位置。若确认根因在共享 HIR 或跨仓 ABI，先记录最小反例和受影响消费者，修订设计及下游验证后实施，不直接改公共线格式。

### 规范增量

| ID | 动作 | 目标 | 修改与原因 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-a2r/ordinary-language-and-stdlib.md | 明确嵌套行传递、显式移动资源记录及合法恢复的支持与诊断边界 | AC-01、02 |
| SD-02 | modify | docs/specs/auto-semantics/array-slices.md | 明确逃逸首诊、关联错误抑制和独立错误保留 | AC-03 |
| SD-03 | modify | docs/specs/auto-test-case/language-feature-matrix.md | 登记同源检查、借用反例及关闭依据。保留其他后端的许可差异 | AC-04 |

按实证回填 W2 状态与 D-1346-03/04、D-1347-04。任务结果数字留本计划。未经验证的未决项继续开放。

## 6. 测试设计

均待执行。T-01 先固化原始输入与实现首败。使用既有 `crates/a2x-worker/tests/conformance.rs` 注册和 `crates/core/tests/cases/plan1347_readonly_slices.rs`。测试中 `tools_available` 的提前返回不能视作实跑。核 rustc 版本、构建命令、实际可执行件和 stdout/退出码，受控拒绝须核实际拒绝阶段和未发生产物执行。

| ID | 输入和路径 | 区分性结果 |
|---|---|---|
| V-01 | 原借入行双拼写。行内容 [4,5]，`total(xs)` 计算长度乘 10 加首元素 | 两份生成物都编译并输出 `value:24`，退出 0。再以调用后读原行及带计数的索引验证有效期和单次求值；既有越界失败仍拒绝 |
| V-02 | 原资源记录合法移动与移后再读的双拼写，补公共 070 的 A2R 检查 | 合法 AV/AC 返回 2，A2R 退出 0 且输出 `value:2`。非法在 lowering 匹配 `A2xReject::unsupported_expr`，由 `ac_a2r_lang.rs` 映射到公共 `backend` / `a2x.unsupported-expr` 并含 `use-after-move`。指出失效来源，不能输出 4。AV/AC 仍报 `mir.use-after-move` |
| V-03 | 同类记录移动后重新完整赋值、分支恢复、未恢复和纯标量记录 | 依 A03 判据逐项核可用性。合法恢复只读到新值，失效路径无法读取。原有合法重借、复制、旧值转移与清理不退化 |
| V-04 | 在已借切片 s 上 `var t = s` 再 `t.len()`，另放独立无效名称，配对合法 `s.len()` | 主诊断和位置不变，无依赖该错误的伪 `len` 诊断。独立错误保留，合法邻例通过 |
| V-05 | 同源三端、原 1086 与更新后的 070、对应 A03 用例 | 按 `(suite, case, check)` 对照 `identity-inventory` 与三组原始报告，核 `source_sha256`、`oracle_sha256` 及 070 新增项。检查值、诊断与实际清理路径，区分有效拒绝、语言缺陷和工具失败。清理用 A2R 自身可观察的持有者与释放结果，不强套 AV 计数 |

专树内按下列入口准备并执行。完整组前先确认 [1359](1359-m3-array-slice-and-store-parity.md) 的测试路径隔离已采用，避免生成旧计划材料。普通 Case 不加 `--timings`，保留各阶段实际计时。每次 `--out` 使用已登记的 `$P` 下全新子目录。

```powershell
$P = 'D:/autostack/plan-artifacts/plan-1360'
$g = @('ace-a2x','ace-source','case-av-language-parity','case-ac-language-parity','case-a2r-language-parity')
cargo t @g --prepare-only
& ./target/debug/auto-case.exe identity-inventory --suite crates/auto-lang/test/cases/language.suite.ad
cargo t ace-a2x --test-name plan1346_dynamic_array_a2r
cargo t ace-source --test-name plan1347_readonly_slices
cargo t @g --out "$P/frozen"
```

实际触及共享语义、降层或运行时则补 `ace-semantics`、`ace-lowering`、`ace-av`、`ace-native` 等对应完整组，按最终组集合重新准备。开发核反例与受影响组，review 核查真实运行和错误敏感性，merge 复验冻结并集。复用身份不变结果。单列其他首败并交原责任人修复，未通过的必验项不得签收。本计划编号触发批量回归核对，交付后按主线收据的 `covered_commit` 在主检出单实例安排 `cargo t all`，不提前将其当作 A2R 专项通过。

## 7. 验收标准

- AC-01（work，V-01）两个同源版本实跑 24，单次求值，调用后来源仍有效。
- AC-02（work，V-02/03）非法投影读取受控拒绝，合法移动、重新初始化和复制判据成立。
- AC-03（work，V-04）首诊、独立诊断和合法邻例均正确。
- AC-04（work，V-05）新增检查实际发现、执行，结果和适用范围可逐项复核。
- AC-05（review）复查生产路径、原始错误、反控、差异边界及 SD-01～03，无弱化预期、未处理警告或遗留调试。
- AC-06（merge）冻结验证、采用与交接、规范和债务、批量触发及清理均有记录。

## 8. 执行步骤

确认后用 `D:/autostack/.wt/lang-1360/auto-lang`、`plan-1360-dev`，按仓规配 auto-down，不建链接。主检出维护此表，材料登记 owner、用途及在途状态。

- [✅] T-01 · work · 接 A01/A03。核 §4 的基线、编译环境、双拼写首败、原 070 与逃逸错误，冻结 V-01～04 输入和预期。AC-01～03。
- [✅] T-02 · work · 接 T-01。修 `lower_coll.rs` 的借入行实参，收紧 1346 worker 双拼写判据。V-01、AC-01。
- [✅] T-03 · work · 接 T-02。核资源根失效和字段读，修复实际调用路径，补合法移动与合流对照。为拒绝路径直接匹配 lowering 的 Err，不能调用原 `emit` 成功助手让 panic 充当拒绝。将 `value:4` 仅留为修复前证据。交 1361 共用接口候选，无需等待整案归档。V-02/03、AC-02。
- [✅] T-04 · work · 接 T-01 与 1359 共享层交接。在 `resolve.rs` 与 `plan1347_readonly_slices.rs` 收敛切片连带错误。V-04、AC-03。
- [✅] T-05 · work · 接 T-02～04 与 1354 的语料版本。更新 070 说明及 A2R 检查，跑 §6，回查同源结果、规范和待修项。V-05、AC-04。
- [✅] T-06 · review · 接 T-05。独立复查 AC-01～04，检查差异、用例选择、警告、格式及 `git diff --check`。AC-05。
- [✅] T-07 · merge · 接 T-06 通过。复验冻结并集，合入，沉淀 SD-01～03、交 1361 与 A09，核批量触发条件并归档。AC-06。
- [✅] T-08 · merge · 接 T-07。摘要折入 §9，核查和清理所有本计划输出，刷新登记。逐树经 wt-guard 确认 clean 后移除专树与分支。AC-06。

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1360 r1 · outcome: pass · next: work（执行确认后）。只完成设计与静态核对，未跑构建或验证。执行时在此记录首败、修复、选例与排除、计时、退出码、产物和逐例回放。

- **2026-12-16 · stage: work (T-01..T-05) · commit: `96a87a07883abd783ef3cfd40893e88ce32d3ab5` · outcome: pass**：
  - **T-01 基线冻结**：基线 `e6d0ca5c15`，`rustc 1.98.0 (88d9e12ae 2026-08-18)`；`plan1346_dynamic_array_a2r`（6/6 PASS，确认修复前 `D-1346-03` 双拼写触发 rustc E0308 `&mut &A2xList<i32>` 且 `D-1346-04` 放行输出 `value:4`），`plan1347_readonly_slices`（23/23 PASS，`D-1347-04` `var t = s; t.len()` 报次生错误），三组 `case-*` `--prepare-only`（`456.456s`），`inventory-before.json` SHA-256 `BABD6D609ECB4054FD1C3894658A164FA3065DDEAD015D2505BBCE2B05F3CECF`（`2948 checks`）；`rg -n "plan-1348" crates/` 零代码命中，测试期间 `plan-1348/` 未被改写。
  - **T-02（闭合 `D-1346-03` / `V-01`）**：`crates/a2x-rust/src/lower_coll.rs` 在 `ExprKind::Call` `shared_list_param` 对借入元素视图（`RExpr::Ref` / `ListGet`）经单次求值 `a2x_coll_list_alias` 共享句柄传 `&mut A2xList<E>`（非 `lang_channel` 走 `a2x_coll_list_clone`）；`crates/a2x-worker/tests/cases/plan1346_dynamic_array_a2r.rs` 收紧 `plan1346_a2r_borrowed_row_to_list_parameter_twin_agrees`（双拼写编译实跑 `value:24\n`）并新增 `plan1360_v01_borrowed_row_single_eval_post_live_two_rows_and_oob`（单次求值 `value:1247\n`、调用后宿主存活、双行同调、越界 `trap:ListIndex`）。
  - **T-03（闭合 `D-1346-04` / `V-02`、`V-03`）**：`crates/a2x-rust/src/lower_coll.rs` 在 `ExprKind::Move` 对 `List`/`Array`/`StrOwned` 与 `record.resource` 资源记录禁克隆并必杀 `moved_locals`（纯标量非资源记录保克隆、`entry_language` 拒显式 `.move`）；在 `Call` 直接解构 `Move` 记 `consumed_names` 避免二次求值；在 `Stmt::Assign` 将复活移到 RHS 与 `!moved_locals` `replace_frees` 判定之后，并在 `FieldPath` 写已移动根时拒 `use-after-move`；在 `Stmt::If` 复用 `ace_a2x_core::semantic_view::block_always_terminates` 做早退感知的并集汇合。更新 `plan1346_a2r_moved_record_with_list_field_twin_agrees` 用 `lower_err` 直锁 `a2x.unsupported-expr` + `use-after-move`，并新增 `plan1360_v03_move_recovery_branches_and_scalar_records`（全恢复 `value:23\n`、双分支恢复 `value:31\n`、早退 `value:2\n`、单分支未恢复/未早退拒绝、`Scalar` 视图与 `.move` `a2x.ownership-required` 对照）。
  - **T-04（闭合 `D-1347-04` / `V-04`）**：`crates/core/src/source/resolve.rs` 在 `var t = s` 报 `source.slice-escape` 后为 `t` 绑定恢复期切片标记以抑制次生 `.len()` 错报；`crates/core/tests/cases/plan1347_readonly_slices.rs` 新增 `plan1360_v04_slice_escape_suppresses_secondary_and_keeps_unrelated_errors` 验证单条 `source.slice-escape`（锚点仍在 `s`）、与 `missing_name` `source.undefined` 共存及邻例 `s.len()` 通过。
  - **T-05（`V-05` / `SD-01`..`SD-03`）**：在 `07_collections/array-type-syntax.case.ad` Case `070`（`av.parity.1346.move-then-read-rejected`）更新说明并追加 `### Probe a2r`；完成 `SD-01`（`docs/specs/auto-a2r/ordinary-language-and-stdlib.md`）、`SD-02`（`docs/specs/auto-semantics/array-slices.md`）、`SD-03`（`docs/specs/auto-test-case/language-feature-matrix.md`）。
  - **§6 五组整套与终态格式化后验证台账**：
    - `cargo t ace-a2x ace-source case-av-language-parity case-ac-language-parity case-a2r-language-parity --prepare-only`（Preparation `413.844s`）+ `--out D:/autostack/plan-artifacts/plan-1360/frozen`（Driver `642.475s`）：
      - `ace-a2x`（`197.251s`）：**PASS**（`705 executed / 705 selected`）。
      - `ace-source`（`32.441s`）：**PASS**（`1416 executed / 1416 selected`）。
      - `case-av-language-parity`（`115.782s`）：`702 PASS`、`2 ERROR`（既有环境 `py.float-args.1129.torch-lr-computed`、`py.reflected.1137.torch-both-sides`）、`346 SKIP`、`1899 NOT_RUN`。
      - `case-ac-language-parity`（`171.59s`）：**PASS**（`589 PASS`、`0 FAIL`、`346 SKIP`、`2014 NOT_RUN`）。
      - `case-a2r-language-parity`（`121.644s`）：`620 PASS`、`1 FAIL`（既有 W1/`PLAN-1361` 已知问题 `av.parity.1090.owned-capture`）、`346 SKIP`、`1982 NOT_RUN`。
    - `verify_1360.py`（exit 0）：`inventory-before.json`（`2948`）-> `inventory-after.json` SHA-256 `F9557017C4291926219BC59C9A8D4F9B674B0397EC84A5BFFB0C7C849403F6DF`（`2949 checks`，`delta=+1` 为 `070 a2r` `RUN`）；`new_checks_passed=1/1`、`ownership_1086_passed=66`、`negative_controls_caught=5/5`。
    - 终态格式化及无警告/调试残留检查后复跑：`rustfmt --check`（改动测试文件 exit 0）、`git diff --check`（exit 0）、改动文件零新增警告、零调试输出；`cargo test -p ace-a2x-worker --test conformance plan1346_dynamic_array_a2r`（`8 passed / 0 failed` in `5.08s`）、`cargo test -p ace-core --test conformance plan1347_readonly_slices`（`24 passed / 0 failed` in `0.13s`）。待 `T-06` 独立复审。
- **2026-12-16 · stage: review (T-06) · commit: `96a87a07883abd783ef3cfd40893e88ce32d3ab5` · outcome: pass**：
  - 独立复审确认 `V-01..V-05` 与 `AC-01..AC-05` 全部满足：`ff_ok=0`、`git diff e6d0ca5c15..HEAD --check` exit 0、`rustfmt --check`（改动测试文件）exit 0、改动文件零新增编译警告、零调试打印残留；`SD-01`..`SD-03` 落地并界定 W1 基线排除项（`av.parity.1090.owned-capture` -> `PLAN-1361`，`py.*torch*` 2 项环境错误），未削弱任何断言或借用旧路径。
- **2026-12-16 · stage: merge & batch (T-07) · delivery_commit: `96a87a07883abd783ef3cfd40893e88ce32d3ab5` · outcome: pass**：
  - `ff-merge` `plan-1360-dev` 合入 `master`（`96a87a0788`），交接 `PLAN-1361`（`A05b` 异步捕获）与 `A09`。
  - 因 `PLAN-1360` 命中 10 倍数批量回归触发条件，在主检出单实例运行 `NEXTEST_TEST_THREADS=4 cargo t all --prepare-only`（Preparation `852.898s`，35 invocations）与 `--run-prepared`（wall `251.555s`，`results_sha256: 3b9ddb2a1bb1b9f1669a2e550abb49da1f0bcb1cde0ba5119f12e80ccaec5ab1`，`source_state: b924a837ae3c69a6b60ad555e2bc49527d83378036931ee197b9f5f058e00fb8`）：`34/35 PASS`（`1622` 原子项执行），仅未改动仓 `auto-media-core` 首跑 `image_pipeline::tests::bounded_teardown_real_owner_failure_still_reclaims`（`1.072s`）失败（61 passed / 1 failed / 2 skipped）；同 `source_state` 隔离重放 `cargo t auto-media-core` **PASS**（`62/62 executed / 0 failed / 2 skipped`，wall `7.452s`，`results_sha256: e381a92abb4e7d5f702d991f1ced53c8e84b00ffbc22c76a7f17957d97cad53c`）。按 AGENTS.md 分别保留首次红与隔离重放绿于 `docs/plans/.last-batch-regression.json` 并刷新至 `last_covered_plan_id: 1360`。
- **2026-12-16 · stage: cleanup (T-08) · outcome: pass**：
  - 在磁盘关闭 `docs/plans/KNOWN-DEBT-AND-RISKS.md` 的 `D-1346-03`、`D-1346-04`、`D-1347-04`（因 `master` 存在历史脏块未暂存/提交），更新 `v06-m3-delivery-roadmap.md` 与 `v06-m3-wave2.md` 并归档本计划至 `docs/plans/archive/1360-m3-a2r-borrows-and-moves.md`。逐树执行 `wt-guard.ps1` 确认 `D:/autostack/.wt/lang-1360/{auto-lang,auto-down}` 均 clean 后移除专树、分支与空组目录，删除 `D:/autostack/plan-artifacts/plan-1360`（含 `batch-all`，实测 `count=7230` 文件，`bytes=1105530255` 字节，无其他散落目录与保留项）并刷新 `.retention/policy.json`。

## 10. 待澄清事项

A2R 实际拒绝点若因共享语义修正而提前，先由语义与适配器负责人核原错误码、源码位置及兼容合同，不能以泛化错误替代。1359 共享文件与 1361 捕获代码重叠时，按 W2 约定串行合入，先在独立入口保留最小反例。
