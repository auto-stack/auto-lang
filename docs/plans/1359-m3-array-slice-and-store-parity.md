---
plan_id: PLAN-1359
status: drafting
feature_name: M3 W2 A04c · 数组、只读切片和共享状态恢复
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-16
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-semantics/fixed-length-arrays.md, docs/specs/auto-test-case/language-feature-matrix.md, docs/specs/auto-test-case/feature-organized-corpus.md]
new_spec_components: []
touched_goals: [GOAL-001, GOAL-003]
affects: [auto-semantics, auto-av, auto-ac, auto-a2r, auto-a2c, auto-test-case]
current_step: 0
total_steps: 7
---

# [PLAN-1359] M3 W2 A04c · 数组、只读切片和共享状态恢复

## 0. 变更摘要

先消除旧数组测试对已归档材料目录的写入，再核定长行作为参数、AGE 定长字段错误、只读切片、共享状态恢复和 A2C 受控拒绝。接收 A04a 的公共定长预期。当前只完成立项。

## 1. 目标

在构造、传递、事件写入和状态恢复后持续保持长度与所有权约束。确认动态与定长维不会混同，非法更新不覆盖旧值。补齐 [D-1348-01、02、03 的 A2C 部分、05、06](KNOWN-DEBT-AND-RISKS.md)，分别记录首败、修复及真实关闭条件。

## 2. 架构方案

沿现有前端和共享表示追踪 `[N]T`，保持 HIR、MIR、ABC、缓存和 FFI 的格式。只在明确的数组元素上下文中确定字面量类型，遵守已有移动规则。AGE 诊断依赖解析后的模型字段类型。AV 从源会话捕获状态，在独立消费程序按布局安装并读回。A2C 保持未接线的边界。

## 3. 技术栈

Rust、Auto、AutoDown、受检 HIR、Typed MIR、AV 快照、原生 PE、A2R、A2Py、A2C provider 与 AGE 模型编译。Windows x64 MSVC。

## 4. 需求分析与背景调查

- [Design 78 §8](../design/78-v06-aace-and-product-architecture.md#m3-wave2)、[第二波](../design/strategy/v06-m3-delivery-roadmap.md#wave-2)、[W2 语言分工](../design/strategy/v06-m3-wave2.md#language)、[Design 80](../design/80-array-types-and-slices.md)和[Design 82](../design/82-fixed-length-array-type.md)界定工作。由[总览](../specs/overview.md)定位[定长](../specs/auto-semantics/fixed-length-arrays.md)、[切片](../specs/auto-semantics/array-slices.md)和[降低](../specs/auto-mir/array-slice-lowering.md)的当前行为。
- 起草基线 `d1429da09b`。[1348](archive/1348-fixed-length-array-types.md) 已交付定长数组。当前解析器把直接传给 push 的方括号字面量先推成 List，AGE 的 insert/remove 可能在 handler 检查先报通用错误。共享状态恢复已有长度和 fixed 守卫，缺少直接覆盖。台账写四个用例，静态回查是三个写入点、五个测试，开工时重新发现。
- 用户已授权拆分、设计和立项。仅限 auto-lang。T-01 为独立测试隔离改动，可先交付给其他计划，后续公共语料等 [1354](1354-m3-public-case-and-array-oracles.md) 与 [1358](1358-m3-scalar-expression-and-text-boundaries.md) 合回后再改。与 [1360](1360-m3-a2r-borrows-and-moves.md) 交接拥有值和切片输入，避免同时修改 resolve.rs 同一函数及 array-slice.case.ad。
- D-1346-02 的动态嵌套列表仍按现有移动规则。D-1346-03/04 与 D-1347-04 的借用、移动和次生诊断归 1360。D-1347-01/02 交模块与库责任方。D-1348-04 的历史性能与并发问题单列，不能借数组计划改限额。D-1346-05 只核 `crates/auto-api-contract/src/contract.rs` 和 `targets/tauri.rs` 的 byte 映射差异并交接口责任方，不据此改公开 ABI。

## 5. 详细设计

### 5.1 清理测试输出依赖

在 [A2R](../../crates/a2x-rust/tests/plan1348_arrays_a2r.rs) 的 compile_and_run、[A2Py](../../crates/a2x-python/tests/plan1348_arrays_a2py.rs) 的 scratch 和 [AC](../../crates/native/tests/cases/plan1348_arrays_native.rs) 的 run 使用每次调用独立、可清理的临时目录。测试持有到所有子进程退出、结果和断言所需内容读回后再释放。覆盖成功、失败与同名并发。禁止按标签删除既有目录，禁止复建 `plan-1348`，对旧路径已有内容仅做前后对照。

### 5.2 语义和诊断

[resolve.rs](../../crates/core/src/source/resolve.rs) 的 resolve_list_method 收到 rargs 时推断已经完成。沿 resolve_method、resolve_args 与 move_marked_value 核实进入顺序。对目标为 `[][3]int` 的 push，在实参仍为字面量时传入元素期望类型，用 resolve_fixed_array_literal 逐维检查，再走 check_push_value。显式移动须能通过，不新增一般 List 到 Array 的转换、自动移动或重复求值。无上下文仍依原规则推成动态列表。

通过 [widget_runtime.rs](../../crates/core/src/source/age_package/widget_runtime.rs) 的 add_model 和 model_transition 定位首诊，仅在确认定长接收者且确属改长度操作时统一报 `source.array-size`，定位原方法与字段。不得让无关非法 handler 绕过检验。沿用 [1348 AGE 测试](../../crates/core/tests/cases/plan1348_age_fixed_model.rs)，同步修正过时注释和两个旧首诊期望。

[1347 测试](../../crates/core/tests/cases/plan1347_readonly_slices.rs) 已明确切片不能 `for x in s`。D-1347-03 本轮在公共语料验证 `source.slice-escape` 与合法下标遍历。不开放迭代，不把验证拒绝写成已实现迭代。接收 A03 的生命周期规则，保留已有切片冻结、解冻、偏移和越界行为。

### 5.3 Store 与 C 出口

[store.rs](../../crates/av-core/src/program_snapshot/store.rs) 内增加私有测试，用 StoreLayout::new、ProgramSnapshot::capture_store 和 install_store 验证独立模块之间的传递。对不兼容 schema 和同 schema 的错误载荷分别施测，后者必须进入 StoreValue::restore 的长度检查。通过 [routed_transaction](../../crates/av/src/age_package/live_session/store.rs) 验证消费端在错误后仍能读到原值、下一次合法更新可提交。

在 `crates/a2x-c/tests/` 新增定长拒绝用例。依 [现有提供方测试](../../crates/a2x-c/tests/legacy_a2c_parity_1297.rs) 走 compile_language_source、SemanticView::from_checked、CTargetProvider::produce_fragments。分别测定长入参和构造，确认合法 Auto 已通过前端，具体错误定位到 C 出口的数组类型或表达式，拒绝后无成功片段或可发布产物。以合法动态列表为同一 Family 对照，不用尝试多个 Family 后任选错误。若发现静默丢长，只修到受控拒绝。

落主后在路线回填实际关闭条目，公共与 A2C 两部分都通过才关闭 D-1348-03。

### 规范增量

| ID | 类型与路径 | 前后及理由 | 验收 |
|---|---|---|---|
| SD-01 | modify `docs/specs/auto-semantics/fixed-length-arrays.md` | 从字面量须先绑局部、两项通用首诊扩为明确元素上下文的移动传参及定长诊断，补 Store 和 A2C 的已验界限 | AC-02、04 |
| SD-02 | modify `docs/specs/auto-test-case/feature-organized-corpus.md`、`docs/specs/auto-test-case/language-feature-matrix.md` | 增加只读切片、嵌套数组和恢复的实际证据入口，区分开放与具名拒绝 | AC-02～04 |

## 6. 测试设计

以下均未执行。在专树根使用 PowerShell，先登记材料目录和 owner。准备清单留在本树默认 target，输出路径每轮新建。逐命令核真实退出码，不跨树借用准备结果。

```powershell
$P = 'D:/autostack/plan-artifacts/plan-1359'
$env:AUTO_PLAN_ARTIFACTS = $P
$env:AUTO_LANG_ROOT = (Get-Location).Path
$suite = 'crates/auto-lang/test/cases/language.suite.ad'
$groups = @('case-av-language-parity','case-ac-language-parity','case-a2r-language-parity')
cargo t @groups --discover-only --out "$P/discovery"
cargo t @groups --prepare-only --timings
& ./target/debug/auto-case.exe identity-inventory --suite $suite
cargo t @groups --out "$P/run"
```

修改前后各取一次清单，使用本树准备的 auto-case。按 [固定组](../../scripts/test-groups.toml)及 [case_inventory / run_case](../../scripts/fixed-tests.py)，在材料目录以短脚本复算每个视图的 `(suite, case, check)` 集合、recipe、source_sha256 和 oracle_sha256，逐项对照 results.json 和各组 report.json 的实际身份。删除一条、复制一条、调换预期摘要、把 SKIP 当通过的副本均须被识别。原件留存到复审。启用项各有唯一真实终态，跳过、未选、首败与重放分列。核实际 AV 执行、AC 原生产物和 A2R 的 rustc 构建与运行，拒绝例核阶段、原因和位置。W1 的 fixed_cost.py 计时汇总曾报错，实跑直接取报告和整命令耗时。

work 做定向反例和受影响完整组，review 独立核查，merge 核冻结提交的组并集。身份和输入未变可复用有效证据。出现 W1 已知失败，保留原断言和组失败，按同版原例复现、核归属及是否新增回归，缺证或本项未过不得签收。Windows 排除 Linux/WSL，专用 Linux 另验。正式性能档单列，批量回归按[最近收据](.last-batch-regression.json)核触发条件。

下列组按实际改动合并选择。T-01 先改路径，按实际测试名定向验证，例如 `cargo t ace-native --test-name ac_fixed_arrays_run`。A2R、A2Py 在 `ace-a2x` 分别选择 `a2r_fixed_arrays_build_with_rustc_and_run`、`a2r_mixed_dimensions_and_array_slice`、`a2py_fixed_arrays_run`、`a2py_mixed_dimensions_and_array_slice_run`。该阶段完整组为 `ace-a2x ace-native`。语义阶段另核 `ace-source ace-av ace-a2c-abi`，共享降低、类型或表示受影响时补 `ace-lowering ace-semantics` 及受影响消费者。每次先 `cargo t <组名...> --prepare-only`，之后定向或以 `cargo t <组名...> --out "$P/rust"` 执行完整组并集，使用新的输出名。

| ID | 可区分的实际验证 |
|---|---|
| V-01 | 核 A2R 两项、A2Py 两项、AC 一项实际编译运行和原值。并发同标签不同目录，模拟失败后确认只回收自有目录，旧目录未生成或原状不变。检查三个源文件无硬编码路径 |
| V-02 | `rows.push([1,2,3].move)` 与先绑定 `[3]int` 再移入结果相同。逐元素标记验证顺序和一次求值。未移动拥有值拒绝，短行或长行报 source.array-length，已成动态列表不能隐式转定长。复验动态行 [1,2] 和 [] 可异长、固定行不可增长，跨包与增量重编译保持长度身份 |
| V-03 | AGE 的 push、insert、remove、clear 必须据定长字段拒绝，元素更新成功。切片空区间、末端、反向、越界分别验值或索引陷阱，`for` 禁止与按 len 下标遍历一拒一过。沿 [AV 切片观测](../../crates/av/tests/cases/plan1347_readonly_slices_runtime.rs) 核分配和最后释放，不用三端同值证明其他端零复制 |
| V-04 | 捕获含定长字段的模型，恢复到同结构、不同本地类型索引的消费程序，读值相同、fixed 保留。换 N 由布局拒绝。保持 schema，破坏后一个字段或内层行长度，核 `global.shared-store: fixed-length array needs exactly` 和需要/实际长度，原模型字段与提交版本不变。复验正常恢复、元素替换和禁止改长 |
| V-05 | A2C 与 A04a 取同一合法定长源和动态近邻，核具体拒绝码、原因和零产物，动态对照须有非空 C 片段。不得以解析失败、工具缺失或任意 Err 代替 |
| V-06 | 三端实跑与 §5 对账，保留 1354 的 16、193、673、2680、250 等独立预期，复验 [跨包](../../crates/core/tests/cases/plan1348_cross_package.rs) 与 [签名身份](../../crates/a2x-core/tests/cases/plan1348_array_identity.rs) |

## 7. 验收标准

- AC-01（work，V-01）三个写入点实际隔离，五项原断言仍成立。其他树可安全复用该修复。
- AC-02（work，V-02、03）显式移动、长度与首诊均可区分，无隐式转换、重复求值或动态列表退化。
- AC-03（work，V-03、06）读、遍历拒绝、越界与资源释放有真实断言，公共语料与 1360 的所有权部分不重叠计数。
- AC-04（work，V-04～06）Store 两种拒绝均命中相应层，失败不污染状态，原消费者可恢复。C 出口受控拒绝，公共部分与原债务逐条对账。
- AC-05（review）独立核 V-01～06、原始首败、未改布局与 ABI、遗漏及规避手段，期望变化有规范依据。
- AC-06（merge）两阶段分别核冻结组和交接。最终回读 SD-01/02、债务、路线、归档和清理结果。

## 8. 执行步骤

确认执行后按仓规建组 `D:/autostack/.wt/lang-1359/auto-lang`、分支 `plan-1359-dev`，配套 auto-down，禁止链接。主检出只做计划簿记。任务登记沿用以下 ID，逐项完成后在 §9 记证据。

- [ ] T-01（owner_stage work，接 W1）先修 §5.1 三个写入点，执行 V-01，交 AC-01。此步不改 suite、矩阵和语义。
- [ ] T-02（owner_stage review / merge，接 T-01）独立核 V-01、冻结隔离阶段受影响完整组，按阶段合回并同步同一专树，交 AC-01、06。保留计划在途，供其余组复用。
- [ ] T-03（owner_stage work，接 T-02）在 resolve.rs 与 widget_runtime.rs 收束定长参数、赋值及首诊，按 V-02、03 验证 AC-02。
- [ ] T-04（owner_stage work，接 T-02）按 §5.3 在 AV 快照与消费端验证恢复，在 A2C 出口核拒绝，交 V-04、05、AC-04。
- [ ] T-05（owner_stage work，接 T-03、04 和 1354、1358 落主）同步最新输入，按 §5.2 补 `07_collections/` 的正反例，按 §6 复验，核 1360 接口，拟定 SD-01/02，交 V-02～06、AC-02～04。
- [ ] T-06（owner_stage review，接 T-05）按 AC-05 核输入、原生与转译产物、恢复前后观测，检查改动区 rustfmt、警告、`git diff --check` 及调试残留。
- [ ] T-07（owner_stage merge，接 T-06 通过）按 AC-06 冻结验收、合入、回读规范与交接，归档至 `docs/plans/archive/`。对账所有输出并刷新材料登记，逐树 wt-guard.ps1 确认 clean 后移除专树及分支，清理本计划材料。

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1359 r1 · outcome: pass · next: work（确认执行并满足首步前置后）。只完成立项和静态核查，未执行验证。后续记录提交、命令、退出码、选择和执行数、排除原因、准备与发现、执行与清理及总耗时、首败和重放、复审结论与清理量。原始材料不入库。

## 10. 待澄清事项

现行切片拒绝已有依据。如需支持直接迭代、免移动、跨类型自动转换或修改 Tauri 字节协议，由语言与接口维护者先提交兼容影响，用户裁定后另案执行。本计划只按当前规则和 D-1348-01 明确的显式移动条件验收。
