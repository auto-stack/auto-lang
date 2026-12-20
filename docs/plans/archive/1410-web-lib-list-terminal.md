---
plan_id: PLAN-1410
status: archived
feature_name: Web 后端有类型的列表与标量生成
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-a2r/ordinary-language-and-stdlib.md]
new_spec_components: []
touched_goals: []
current_step: 5
total_steps: 5
---
# PLAN-1410 · Web 后端有类型的列表与标量生成

## 0. 变更摘要

**当前进度 5/5**。已归档。实现与 `SD-01` 已合入 `master`，Windows V-03 同归档重跑 718/718（原 66 项全过）并经两端核对。见[交付报告](../../reports/plan-1410.md)。Spark 端清理见 §9；Windows 本机清理与 1410 批次回归到期核查留 Windows 主检出承接。

受 TERM-029、UI-280 原样工程编译失败触发。只修语言仓 Rust 生成，独立取号，不代产品或 S5b 签收。

## 1. 目标

使已支持的 List 读写、标量转换及相关参数在后端模块正确生成可运行 Rust，保留非 List 接收者和既有 ABI。

## 2. 架构方案

在现有 ACE 后端模块生成器用类型和调用签名选分支。区分全局锁和局部、值与引用。调用方继续持有包及 UI 责任。

## 3. 技术栈

Rust、ACE AST、ace-a2x-rust、cargo t、aarch64 Linux。

## 4. 需求分析与背景调查

依据 docs/specs/overview.md、多目标条目与 docs/specs/auto-a2r/ordinary-language-and-stdlib.md，核 PLAN-1320 后 crates/a2x-rust/src/web_lib.rs 的 emit_web_module 及 crates/auto-generation-core/src/shared_generation.rs 的 transpile_db_to_rs。基线 4c065e47e，取号前在途 1400～02、1408～09 无重叠。真实 C05 经 UI-280 侧车修复后 447 个编译错误，含 i64 直接 Vec.get、返回 Option、缺 set/str。UI 负责独立的模块接线、终端事件与窗口。

## 5. 详细设计

限定 web_lib.rs 及受影响的同层用例。按已知类型选择生成表达式，避免全局 Mutex 重入、移动后复用和重复求值。沿现有 Index 与标准操作语义，不改变 AV 或 CLI，不按产品名特判。用原样产品发射复核，拒绝手改产物。

### 规范增量

SD-01 修改 docs/specs/auto-a2r/ordinary-language-and-stdlib.md，补明 Web 后端的 List 读写、所有权和受支持标量边界，AC-01、02。不变更里程碑。

## 6. 测试设计

V-01 专树下新建最小正反例，cargo test --locked -p ace-a2x-rust --lib 指定过滤，核实际生成、类型和同锁参数。V-02 由 UI-280 在自有专树解析同一冻结源码，原样发射并编译 AutoTerm，核实际执行和独立消费者缺口。V-03 冻结门 cargo t ace-a2x，涵盖 a2x-rust 与 worker 集成，原配置 performance 排除。无 AST、AV、共享编译器或其他仓测试所有权变化。大编译前查全机占用，记录时间、发现、通过、排除与清理。

## 7. 验收标准

AC-01 work · V-01 列表值读写、标量转换与参数正确，原非列表路径保留。AC-02 work · V-02 语言侧错误消除，以实际产物复核。AC-03 review · 独立复审冻结差异、锁和可执行反例。AC-04 merge · V-03 固定组通过，规范沉淀、归档和守卫清理，单独核批量到期。

## 8. 执行步骤

- [✅] T-01 work · 建独立专树和材料，查调用与复现，V-01。
- [✅] T-02 work · 接 T-01 补生成和正反例，V-01，AC-01。
- [✅] T-03 work · 接 T-02 原样消费 V-02，AC-02。
- [✅] T-04 review · 接 T-03 核冻结差异与 SD-01，AC-03。
- [✅] T-05 merge · 接复审 V-03 固定组与本地收尾，AC-04。

## 9. 复审记录

### 两端核对与归档（T-05）

2026-12-20 · stage: merge · r1 · `canonical_verified` / `archived`。Spark 主检出 `master` 核至 `048d13e436fa87b80a7e50baf962b2594585ebb0`（与 `origin/master` 一致，含 `00145dec1` 及排期核对文档提交 `048d13e43`）。确认 `61bc49475e4e48b9fb243e4c81d6263fef5acdbf` 为 Windows 实测提交 `0f7dfb336cc4b21e955bcafbed334070a95d158a` 及当前 `HEAD` 祖先，且 `61bc49475..0f7dfb336` 对六个 A2X 包、`SD-01`、`scripts/test-groups.toml`、`Cargo.lock` 零差异；三处 `Cargo.lock` SHA-256 均为 `5808a67e99459d7142c40ace3ca1022b62340841a8e63e108ccb2b872d611c40`，同组 `auto-down` 均为 `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`。Windows V-03 回传提交 `2ff88c0ac` 已在主线；本机 `master1410-61bc49475e` 的 `prepared.json` 与 `results.json` SHA-256 实算复核与下文记载一致。

[SD-01](../../specs/auto-a2r/ordinary-language-and-stdlib.md#web-后端模块中的列表与标量plan-1410) 在 `HEAD` 保持不变（后续 `PLAN-1413` 仅追加独立小节，无覆盖）。[交付报告](../../reports/plan-1410.md)已发布，内部与外部链接均已更新至归档路径。批量回归台账 `docs/plans/.last-batch-regression.json` 仍停在 `last_covered_plan_id: 1373` / `covered_commit: f9486f370d8944e70cfc6c3b94907d8dddef64d9`；`1410` 为 10 的倍数，按仓规 Spark 不运行全批也不推移指针，留 Windows 主检出单实例 `cargo t all` 队列核查。Windows 本机 `D:/autostack/.wt/lang-1410` 与 `D:/autostack/plan-artifacts/plan-1410/auto-lang/r01` 清理留 Windows 端执行。Spark 端守卫清理见本节末尾回执。

### 2026-12-20 · Windows 验证与 Git 回传

用户已授权分两步交付。Spark 先将实现和 SD-01 合入 `master` 并推送。Windows agent 从 `origin/master` 接手 T-05，完成原生 V-03 后通过 Git 回传。r1 的验收范围不变，AC-04 仍待签。以下安排取代早先等待授权和暂停推送的记录。

1. 在 Windows 已切到 `master` 的干净主检出执行 `git fetch origin master`，确认 `git merge-base --is-ancestor 61bc49475e4e48b9fb243e4c81d6263fef5acdbf origin/master` 成功，再用 `git merge --ff-only origin/master` 更新 `master`。若主线已前进，核对新增差异并记录实测提交。旧远端 `codex/lang-1410` 仅保留复审历史，不从它取件。
2. 查 `git worktree list`，按仓规在同版 1410 专树操作，核同组 `auto-down@48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`。准备原生 Win64 MSVC、Windows SDK、Python、Node 和 tsc，检查构建占用。在本机登记独立材料目录，清除外置 `CARGO_TARGET_DIR`。在专树用 PowerShell 运行下列命令，每次重放使用新目录。

```powershell
$P = "D:/autostack/plan-artifacts/plan-1410/auto-lang/win-$(Get-Date -Format yyyyMMdd-HHmmss)"
New-Item -ItemType Directory -Path $P -ErrorAction Stop | Out-Null
$env:RUST_MIN_STACK = '67108864'
$env:NEXTEST_TEST_THREADS = '4'
cargo build --locked -p auto-lang --bin auto-case -p ace-a2x-worker --bin a2x-worker
if ($LASTEXITCODE -ne 0) { throw '工具构建失败' }
cargo t ace-a2x --prepare-only --debug-tools --out "$P/prep"
if ($LASTEXITCODE -ne 0) { throw '固定组制备失败' }
cargo t ace-a2x --run-prepared "$P/prep/prepared.json" --out "$P/verify"
if ($LASTEXITCODE -ne 0) { throw '固定组未通过，请保留首次失败记录' }
```

3. 核对 `results.json`、子进程和逐项终态，确认下列 66 项实跑并通过完整断言，包括混合用例的后续步骤。保留平台原条件，Windows 不跑 Linux/WSL 用例。按实际发现数对账，条件排除单列。若有失败，保留首败，必要修复在专树复审后重跑，仍未通过则保持 T-05 开放。
4. Windows agent 在主检出本节记录实测提交、依赖、工具版本、命令、耗时、退出码、分母和 66 项结果、排除与重放、两份 JSON 的 SHA256。按仓规合入必要修复，提交验证摘要，经 `git push origin master` 回传并核对远端。原始材料留在对应机器。最终签收时核对两端提交、归档和各自的守卫清理，按 1410 批次条件单独核 Windows 主检出的 `cargo t all`。Spark 在回传前冻结专树和材料，不并行改本案或移动批次指针。

<details>
<summary>Windows 逐项核对清单（66 项，固定组仍需完整运行）</summary>

1 项为 `ace-a2x-rust::a2r_l1_stdlib_and_c_provider_1245$a2r_platform_rt_157_ops_compile_and_execute_via_rustc`。其余 65 项全名为 `ace-a2x-worker::conformance$模块::用例`。按全名升序、UTF-8、每行以 LF 结束的 SHA256 为 `2f4f6260920dfee0229d7fc7ecdad21ab1a6259875ac78374aa90ef3eaed7d22`。

| 模块 | 数量 | 用例 |
|---|---:|---|
| `a2c_coll` | 15 | `a2c_coll_branch_exit_frees` `a2c_coll_budget_trap` `a2c_coll_decl_dependency_invalidation` `a2c_coll_exit_cleanup_matrix` `a2c_coll_fault_matrix_every_allocation` `a2c_coll_fault_resource_and_ledger_balance` `a2c_coll_helper_probe_same_runtime` `a2c_coll_list_index_trap` `a2c_coll_loop_poll_cancel` `a2c_coll_required_values` `a2c_coll_true_ranged_increment` `a2c_coll_variant_arm_negative_controls` `a2c_coll_view_surface_negative_controls` `audit1036_loop_03_c_continue_backedge_polls` `audit1036_loop_03_c_owned_cleanup` |
| `a2c_coll_restore` | 1 | `coll_restore_pure_p0_then_next_edit_then_restore_again` |
| `a2c_restore` | 1 | `c_restore_pure_p0_then_edit_then_restore_again` |
| `a2c_rt` | 7 | `a2c_rt_cleanup_counterexample_events` `a2c_rt_fault_alloc_resource` `a2c_rt_modes_matrix` `a2c_rt_receiver_once_before_args` `a2c_rt_required_four` `a2c_rt_text_char_surface` `a2c_rt_warm_fragment_edit_and_identity` |
| `a2c_rt_method_warm` | 4 | `a2c_rt_free_fn_in_type_source_warm_edit` `a2c_rt_method_decl_change_and_owner_rejections` `a2c_rt_static_method_body_warm_edit` `a2c_rt_view_method_body_warm_edit_phases` |
| `a2c_rt_resource` | 2 | `a2c_rt_deep_clone_fault_matrix_in_process` `a2c_rt_exit_paths_ledger_balanced` |
| `a2c_rt_restore` | 1 | `rt_restore_pure_p0_then_method_edit_then_restore_again` |
| `a2c_scalar_semantics` | 2 | `c_full_corpus_true_chain` `c_smoke_b01` |
| `a2x_decl_env_929` | 1 | `decl_env_first_edit_after_restore_zero_whole_parse` |
| `aggregates_semantics` | 2 | `aggregates_965_control_effects_c` `aggregates_c_true_chain` |
| `audit1033_axtx` | 3 | `audit1033_axtx_01_c_coll` `audit1033_axtx_01_c_rt` `audit1033_axtx_01_c_scalar` |
| `cert_execution_941` | 1 | `c_real_actual_and_reference_raw_terminals` |
| `choose_instances_935` | 3 | `a2x_choose_original_value_42` `a2x_choose_swapped_value_0` `a2x_multi_param_instances_value_42` |
| `const_instances_963` | 3 | `a2x_const_value_three_value_63` `a2x_const_value_two_value_42` `a2x_two_values_value_105` |
| `default_args_963` | 3 | `a2x_default_argument_explicit_override_value_70` `a2x_default_argument_named_hole_value_42` `a2x_default_argument_omitted_value_42` |
| `dynamic_964` | 1 | `a2x_fstring_value_42` |
| `generic_records_963` | 7 | `a2x_bounded_wrapper_value_5` `a2x_generic_record_body_change_value_301` `a2x_generic_record_two_instances_value_300` `a2x_generic_record_value_300` `a2x_spec_default_body_value_7` `a2x_spec_explicit_impl_value_37` `a2x_spec_override_value_9` |
| `numeric_semantics` | 1 | `numeric_c_true_chain` |
| `plan1116_t01_pilots` | 1 | `t03_probe_use_rs_foreign_real` |
| `plan981_gfx_a2c_cl` | 6 | `p981_gfx_a2c_cl_f32_value_channel_locals_params_returns` `p981_gfx_a2c_cl_host_fault_folds_into_a_typed_trap` `p981_gfx_a2c_cl_image2d_owned_str_out_reaches_the_caller` `p981_gfx_a2c_cl_image2d_str_wrapper_trap_folds_zero_effect` `p981_gfx_a2c_cl_mutant_host_value_flips_the_result` `p981_gfx_a2c_cl_sweep_and_segment_run_through_the_real_host_abi` |

</details>

### Windows V-03 回执 · 2026-12-20

原生 Windows x64 实测通过。主检出已有并行文档改动，在本机 fetch origin master 并验证 `61bc49475e4e48b9fb243e4c81d6263fef5acdbf` 为祖先，主线和远端同为 `0f7dfb336cc4b21e955bcafbed334070a95d158a`。直接从该远端版本建立干净专树 `D:/autostack/.wt/lang-1410/auto-lang`，同组 auto-down `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`。核六个 A2X 包、SD-01、固定组脚本及配置与 Spark 合入版无差异，Cargo.lock SHA-256 `5808a67e99459d7142c40ace3ca1022b62340841a8e63e108ccb2b872d611c40`。使用本树 target，单编译任务、测试并发 2、RUST_MIN_STACK=67108864。材料登记在 `D:/autostack/plan-artifacts/plan-1410/auto-lang/r01`，记为 P。Rust/Cargo 1.98.0，nextest 0.9.138，MSVC 19.44.35222，SDK 10.0.26100.0，Python 3.14.2，Node 25.2.1，TypeScript 5.9.3。

- 依次按上文命令执行。先 `cargo t ace-a2x --select-only` 1.661s，工具 build 加 --offline 775.347s，--prepare-only --debug-tools 1884.987s，均 exit 0。P/prep/prepared.json SHA-256 `bebf32f397d8e1e6030c8fb67afd472b7817a5e9d14e03e74ae61219036f8e55`，归档包 SHA-256 `a544652a32fef31c16b466fd1dee12c0ce0bc7104298793a0653836129ba9f8b`。
- 首轮 `--run-prepared` 至 P/verify，发现 10.307s、执行 249.831s、整命令 261.652s，exit 1。706/718，原 66 项与 web_lib 11 项全过。显式 A2PY_PYTHON 指向系统 Python，未加载宿主的 NumPy 和 Torch，导致 Python 的运算符、浮点参数与切片共 12 项失败（Torch 7、NumPy 5）。results.json SHA-256 `ada6b6ee9b29966fa70d7b7ee9700f52119dd3271a112d8ebe79ad7166b7dbba`。
- 恢复原环境 `D:/autostack/.tools/a2py-py314-numpy/Scripts/python.exe`，原机导入 NumPy 2.5.1 与 PyTorch 2.14.0+cpu 2.143s，exit 0。未改实现、夹具、时限或名单。用同一归档重跑 `cargo t ace-a2x --run-prepared "$P/prep/prepared.json" --out "$P/verified"`，发现 8.068s、执行 273.792s、驱动含清理 282.061s、整命令 283.096s，exit 0。P/verified/results.json SHA-256 `d3f01c3a47e89a8e259efc3f8a221aee33dc78151e5aaad31e84b9bfd727d02a`。
- 发现 736，性能排除 3，原忽略 15。逐一核对 718 个实跑键的 discovered、started 和 ok，worker 299、Rust 192、Python 128、TS 82、core 16、store 1，均通过。首轮 12 个原生 ignored、3 个仅 started。复跑原忽略中有 11 个带原生 ignored 事件，另 4 个只见合成 started，均有发现清单的 ignored 标记。11 项 native_unselected 已含于 15，不另扣。gate_passed 与 child_validation.valid 均真，无未执行、无错误。全组键按上方规则摘要 `01ad01393f8045930590ce6869d1761cf47af56edf170e6acd89126f44f7dc3b`。Windows 不执行 Linux/WSL 专测。
- 本节 20 个模块的 65 项加 1 项独立 Rust 用例，逐名还原 SHA-256 `2f4f6260920dfee0229d7fc7ecdad21ab1a6259875ac78374aa90ef3eaed7d22`，两轮均 66/66。web_lib 11/11，较 1399 r02 的 714 项仅多该模块 4 项。保留 Spark 端原始失败，Windows 口径不与 Spark 相加。

独立复核直接比对 54 个测试二进制的两份发现结果、原始事件、分组和汇总 JSON，确认两轮预制清单、归档和测试键相同，发现、执行、驱动的退出码依次为 0/100/1 和 0/0/0，Python 运行环境不同，每个实跑项各有一次启动与终态。复跑四项只有 started 的原忽略分别为 plan1192_hidden_record_free 三项和 plan1193_a2r_topdown_png_and_touch 一项，已核源码显式 ignore。正常运行的 discovery_complete 为 false，仅 --discover-only 使用该字段。Windows V-03 已通过。回传范围为本节摘要。两端最终提交核对、归档与各机守卫清理在回传后处理，AC-04 和 T-05 尚未勾选。1410 批次触发另核，不移动批量指针。

### Spark 主线合入复核

2026-12-20 · stage: merge · r1 · 实现与规范已合入，V-03 仍待 Windows。专树变基前后干净，链接检查无命中。以原基线 `6be645532` 限定本案五项，变基到 `cd37f0a9a`，再快进 `master` 至 `61bc49475e4e48b9fb243e4c81d6263fef5acdbf`。`git range-diff` 五项等价，依次为 `a8c60aa60→280fe8a62`、`d57a491e1→8025724aa`、`832185d2c→862546472`、`945b78f5e→eb8851f2d`、`48c40fb2b→61bc49475`。合入后核对 `crates/a2x-rust` 与独立复审版 `feeaa232c` 相同，[SD-01](../../specs/auto-a2r/ordinary-language-and-stdlib.md) 与 `48c40fb2b` 相同。`git diff --check` 通过。

主线更新了前端、锁文件及 worker 的 ARM64 FFI 分支。在已登记的 `plan-1410/auto-lang/master1410-61bc49475e` 目录记录新一轮结果。Cargo.lock SHA256 为 `5808a67e99459d7142c40ace3ca1022b62340841a8e63e108ccb2b872d611c40`。沿用下方 Spark 环境、原生工具与测试命令，核过全机占用，未外置 Cargo target。

- 选择 0.096s，工具构建 35.824s。V-01 全命令 44.527s，实跑 0.06s，11/11 过，过滤 7，均退出 0。编译仍有未改文件的既有告警，`web_lib.rs` 无告警。
- V-03 完整 `ace-a2x` 制备 104.256s，退出 0。验证 79.823s，组内含发现与清理 78.515s，nextest 68.451s。发现退出 0，执行 100，驱动 1，`child_validation.valid=true`，`gate_passed=false`。发现 681，原忽略 15 及性能排除 3，实跑 663，597 过、66 失败，未跑 0。与上次逐名比对，选择与终态均一致，11 个 web_lib 全过。
- 63 项直接报告 cl.exe 依赖，另以同树 `a2x-worker` 重放 identity，C 目标报 MSVC 需要 Windows（退出 2），Rust 对照通过（退出 0）。余下两项分别停在 DLL 导入库和命名管道断言。保留全部首败和后续未达断言。
- 本轮 `prep/prepared.json` SHA256 为 `8b07afa62f6486c8786908d9bf2cc2901746181a3325643016d7e752fbcb41f0`，`verify/results.json` SHA256 为 `136ec56299059417179f1534141bb7be8376daa65dc8629977101a88ed018805`。

### 此前的复审与执行记录

2026-12-20 · stage: merge · blocked · [收尾复核](../../reviews/plan-1410.md) 1dfb36478。独立复审人核对 681 = 663 实跑 + 15 原忽略 + 3 性能排除，12 个 native_unselected 包含在 15 内。剩余 66 个实际失败点均需 Windows 或 MSVC，混合用例未到达部分未经验证。prepared 与结果哈希再次一致。aefc389a1 相对本次复审后主线只有文档变更。专树 48c40fb2b 与审核版剔除 docs 后零差异，T-05 未完成。

- 续验使用含 48c40fb2b 全部实现的同源 Windows 专树、MSVC、原生 DLL 和命名管道环境，按本平台重新制备 `cargo t ace-a2x --prepare-only --debug-tools --out <本案目录>/win-prep`，再用 `cargo t ace-a2x --run-prepared <本案目录>/win-prep/prepared.json --out <本案目录>/win-verify`，核总分母与 66 项的实际执行和完整断言。不得复用 Linux 二进制或删除原始失败。合入前复核新主线和锁、固定组及批量触发。
- 未授权跨平台拆分时保留 codex/lang-1410 和兄弟树、专树目标及 plan-artifacts/plan-1410/auto-lang。TERM-029 独立验收与清理不影响本案。受检 E4 的源、工具和使用范围见产品计划。

stage: merge · frozen gate blocked · 复审后主检出 6be645532，专树守卫清，range-diff 3c9ad6f85→a8c60aa60、fb23f4563→d57a491e1、21802573a→832185d2c、feeaa232c→945b78f5e 四项等价，规范待交付 48c40fb2b01e85f370b056de704ac70d54f26303。crates、锁与审查版一致。AC-04 仍未签，未把 Windows 失败改成跳过。

- V-03 全机核空档，5 jobs，NEXTEST_TEST_THREADS=4。cargo t ace-a2x --select-only 首次因外置 CARGO_TARGET_DIR 被驱动拒绝 0.254s，清除覆盖后选择 0.291s。--prepare-only --debug-tools 全命令 107.496s，驱动 107.351s，prepared.json SHA256 7ea653884796d9af41cfb6e2716b9e8e0b2d6f8969a69075fac1fc812e14d326。--run-prepared 同组全量首次 56.027s，589 过、74 失败。
- 增补 cargo build --locked --offline -p auto-lang --bin auto-case -p ace-a2x-worker --bin a2x-worker -j5 原生工具 54.058s。设置 A2PY_PYTHON=/usr/bin/python3、RUST_MIN_STACK=67108864，按相同 prepared 全量重放 75.510s，组 74.313s 包含发现和清理，nextest 64.718s。Python 路径 2、原 500 层深度 2、真实 auto-case 4 均转绿。发现退出 0，run 退出 100，驱动 1，child_validation 有效，执行 663，597 过、66 失败，not_run 0，nextest 总计 18 跳过，驱动明列 ignored 15 和 native_unselected 12，口径重叠不加总。新增全局列表、文本、作用域、调用后复用分别 0.066、0.052、0.052、0.052s，web_lib 11 项全部通过。结果 SHA256 f82cf0b9eb91cb97f407145175489d1c30224a956ccac3e2ebeddbf91d24402a。
- 平台核验。63 个失败明示 MSVC cl.exe requires Windows。cert_execution_941 的 c_real_actual_and_reference_raw_terminals 另以同树 a2x-worker identity 复现 C 目标同诊断退出 2，Rust 对照 0。plan1116 的 t03_probe_use_rs_foreign_real 要求 MSVC 的 f0_text_provider.dll.lib。a2r_platform_rt_157_ops_compile_and_execute_via_rustc 断言命名管道 srv > 0，rt_sys_ext.rs 在非 Windows 明定返回 -10。66 个失败全名按 run.stdout test failed 的 name 升序逐行含末换行 SHA256 2f4f6260920dfee0229d7fc7ecdad21ab1a6259875ac78374aa90ef3eaed7d22。等待按平台交接裁定或同版 Windows 完整绿。既有批次 covered_commit f9486f370d8944e70cfc6c3b94907d8dddef64d9 后 1380、1390 在 Windows 队列，1400 未归档，按 1390 §9 与 Spark 指南第 69 行，本机不改批次指针。


stage: review · final pass · feeaa232c · AC-01～03 和 SD-01 通过，见[独立复审](../../reviews/plan-1410.md)。AC-04 交 merge。

stage: work · 第二轮修复 pass · feeaa232c414e13840519d31f13cd430a5618a78。把 receiver 与下标写入的读取独立计数，按词法绑定在发射点区分局部和全局。对 xs 传值再 set、形参 ys 遮蔽同名全局再 set/get 两个旧版 E0382 都重放，值分别为 5 与 6，保留并通过首轮所有反例。V-01 11/11，过滤 7，运行 0.06s、全命令 1.335s，探针制备/发射/编译/执行 0.913/0.062/0.187/0.012s，均退出 0。V-02 c8 以 UI-280@1a7dbaed 和 TERM-029@ec8812a 原样发射 1.435s，生成 main.rs SHA256 3a053c9e7f0d8d077b056521fe26d92440f0b1954d662afa4f518cd6ddf02f92，Cargo.lock cb4bc3e537ae02c18a507d168b01a683b69c1f117858c2dd412bf262dd8251e3，编译 23.489s 零错误。产物、运行及下游窗口由对应两案继续核验。
stage: review · final needs_fix · r1 · 21802573a。独立复审确认首轮四项已修，AC-01、03 另发现传值后 set 的 E0382。首轮仅以 set 或 get 开始，未在前面加一次取所有权的调用，读计数错误被遮住。补入 first(xs) 后写入、同名全局 ys 遮蔽后读回的执行断言，旧版两处编译均重现 E0382。修正方向为读取与突变分别统计，保守计入同名接收者，由作用域判断全局。重新打开 T-02、03。

stage: work · repair pass · 21802573abb400fd7f14fe448b0d866ab61ec976。前轮反例均已在旧生成物编译或运行复现，见[复审](../../reviews/plan-1410.md)。set 纳入突变登记，块退出恢复外层符号，全局 clone 与 set 两实参分语句，推断数组将文本存储归一为 String。V-01 10/10 过滤 7，运行 0.07s，全命令 1.417s。V-01 外部重放新增只 set 的 xs、局部遮蔽后读全局、推断列表和嵌套 clone，结果 42、5、甲、id42、乙!。制备、发射、编译、执行分别 0.873/0.073/0.166/0.002s，均退出 0。V-02 UI-280@1a7dbaed 同源 c7（c6 错传语言工作组作 UI 根，发射 1.428s 拒绝），原样编译 30.245s、finalize 15.934s，main.rs SHA256 6b631be64afad0dba769202637c5c7e6aa3b8dd6af6b2106bb58a0632a2f4c48，ELF b24d07b78eea7edd755ab4c642d3ee09437323a3f6b9680d941121e9f1cf751b。申请重新复审。

stage: review · final needs_fix · r1 · fb23f4563 · 独立上下文 lang_review 发现 AC-01、03 未通过。仅 set 的形参未标可变，ids.set(0, ids.clone().get(0)) 持锁至 match 结束，块内遮蔽泄漏，推断文本数组值类型有误。已重现 E0596、去掉首例后 timeout 3 退出 124，重开 T-02、03，保留原 V-02 消费记录。

stage: work · r1 · pass · AC-01、02。用户明确确认按语言仓规独立处理 C05 的生成问题。契约 849672679 §1～8，专树 /home/zpm/.codex/worktrees/lang-1410/auto-lang，codex/lang-1410，auto-down 48cd962，rustc 1.100.1，Linux aarch64，冻结 fb23f456386daa5f2a4babaa13770affb40b1199。无其他仓改动在此树。材料 ~/autostack/plan-artifacts/plan-1410/auto-lang。

- V-01 · 先核全机，dev 离线、5 jobs，cargo test --locked --offline -p ace-a2x-rust --lib web_lib::tests -- --test-threads=1。原 7/7 0.07s 全命令 46.052s，3c9ad6f85 后 9/9 0.06s 全命令 1.771s，冻结 9/9 0.06s 全命令 2.358s，均过滤 7，退出 0。新增全局 ids.push/set/get/str 及局部字符串、命名原生项与 auto.json 区分。生成层补 non-core auto.<module> 的具名导入，与既有整模块同源。静态守卫在值取出后释放，set 的匹配绑定不捕获调用者局部。无新增告警。固定组与单项实测由 merge 复核。
- V-01 外部反例 · rustc --edition=2024 使用 UI-280 同树产物 libace_a2x_rust-69c868360b6619e8.rlib 调 emit_web_module 后，编译未编辑的输出并执行断言。初次只列 rlib 漏过程宏，改列全路径又触发 collect2 参数过长，-Ldependency 加 .so 解决，制备/生成/编译/执行为 2.809/0.076/0.159/0.002s。ids.push(41)、ids.set(0,ids.get(0)+1)、ids.push(ids.get(0))，字符串列表拼接及同锁赋值读回 id42。局部列表名 idx 的 set 和中文乙! 通过。无超时、无死锁。
- V-02 · UI-280 在专树内以同提交 detached 语言树，emit-aunix-a2r-app emit --package-target spark-arm64-dev --emitter rust-ui 后 cargo build --locked --offline -j5 --bin autonix-auto-term。最初 447 错误，3c9ad6f85 后仅产品混合 String 与 &str 的 9 处，产品侧车接受 AsRef 后为零。最终 c4 工程源 b39d1025ed5565174cea7a2d52a6412bfda0850b5f88802f590e8c5cbdc2e8e6，编译 45.739s，strip --strip-debug 后 ELF 9b0e61dfc58df37768402eb32887610acad5edaaf3dc1981420e9e5692118086，独立 RQ 宿主实跑 pwd、stty、sleep 中断、复用及 exit 37，进程退出 0。UI 生成物既有命名/未使用类告警另由 UI-280 核。仅签后端模块生成，其他窗口与平台归各案。
- SD-01 拟写入既有普通语言规范。Web 后端对已知 List 的 get 返回元素值，set 写回变量所持列表，受检下标沿 Rust Index，越界不作缺省恢复。全局读取不跨调用持锁，标量 str 生成 to_string，非核心 auto 模块具名导入落 crate。保持现有 stdlib 及其他生成器边界。

stage: new · r1 · outcome: pass · 用户针对 C05 生成失败已明确授权按语言仓规独立处理、定向验证及本地合入，已呈示具体范围，无推送或发布。

**2026-12-20 · 排期核对**　[顺序 0 · Spark](../../design/strategy/v06-m3-m35-execution.md#spark)。Windows 回传 718/718，原 66 项全过。Spark 核 2ff88c0ac、原树与接收提交，完成 T-05 归档清理。十号批次由 Windows 主检出核收据，不重复跑已验项。 本次仅更新分工，未新增实测或签收。

### Spark 端守卫清理回执

2026-12-20 · `cleaned` · Spark 端 pass（归档提交 `ff6ccc1ee1acb59e90528a770f9aeaffc0d7a92d`）。清理前核对分支祖先（`codex/lang-1410` @ `61bc49475e4e48b9fb243e4c81d6263fef5acdbf` 为 `HEAD` 祖先）、两专树干净、无持有项。三目标均经 `scripts/check-junctions.sh`、全深度 symlink 扫描（0 命中）、`findmnt -R`（0 子挂载）、`ps` 与 `/proc/*/cwd|fd` 占用核查（0 命中）。

- `/home/zpm/.codex/worktrees/lang-1410/auto-lang`：64,407 文件 / 26,702,791,559 B，经 `git worktree remove` 移除（`1.7711s`）。
- `/home/zpm/.codex/worktrees/lang-1410/auto-down`：1,376 文件 / 27,489,546 B，经 `git worktree remove` 移除（`0.0313s`）。
- 本地分支 `codex/lang-1410` 先 `--unset-upstream` 再 `git branch -d` 删除（保留远端 `origin/codex/lang-1410` @ `48c40fb2b01e85f370b056de704ac70d54f26303` 作复审历史）；空组目录 `/home/zpm/.codex/worktrees/lang-1410` 已 `rmdir`。
- `/home/zpm/autostack/plan-artifacts/plan-1410`：2,429 文件 / 2,799,421,869 B，已整目录移除（`0.382s`），复核与空组目录均不存在；`auto-lang` 与 `auto-down` 的 `git worktree list` 均无 `lang-1410`。
- `policy.json` 中 `PLAN-1410` 登记已标记 `deleted`、无持有。Windows 本机 `D:/autostack/.wt/lang-1410`、`D:/autostack/plan-artifacts/plan-1410/auto-lang/r01` 清理及 `1410` 十号批次回归核查仍留 Windows 主检出承接。

## 10. 待澄清事项

Spark 端 T-05 归档收尾已完成（见 §9）。Windows 本机 `lang-1410` 专树与材料守卫清理，以及 `1410` 十号批次回归核查，由 Windows 主检出按仓规承接。非语言消费问题交还各自责任仓。
