---
plan_id: PLAN-1348
status: archived
feature_name: fixed-length-array-types
author: [Codex]
created_at: 2026-12-13
updated_at: 2026-12-15
plan_revision: 3
supersedes_spec_components: [docs/specs/auto-syntax/grammar-contract.md, docs/specs/ace-migration/m2-age.md]
new_spec_components: [docs/specs/auto-semantics/fixed-length-arrays.md]
touched_goals: [GOAL-001, GOAL-003]
affects: [auto-syntax, auto-semantics, ace-migration, auto-av, auto-ac]
current_step: 0
total_steps: 5
---

# [PLAN-1348] 定长数组 `[N]T` 与混合维度的长度校验 · D 期与整体验收

> **r3（2026-12-14 用户裁定）**：本计划按 [Design 82](../../design/82-fixed-length-array-type.md) 修订为四期中的 **D 期与最终整体验收**。A、B、C 三期分别是 [PLAN-1355](../1355-array-type-mir-and-wire.md)（MIR、`ArrayNew` 与线格式）、[PLAN-1356](../1356-array-type-frontend-and-lowering.md)（前端、HIR、降层与 AV）、[PLAN-1357](../1357-array-type-codegen-backends.md)（AC、A2R、A2Py）。本计划保持未完成状态直到 D 期验收通过；路线图与 Q0（[PLAN-1352](1352-q0-test-cost-baseline.md)）以本计划完成为前置的条件不变。下方 AC-01 至 AC-04 的验收范围不缩减：其中已由 A/B/C 三期交付的部分在 D 期做跨期整体验收，其余（混合维度、数组切片、AGE 与生成器）在 D 期实施。

## 0. 变更摘要

让长度参与类型检查、跨模块签名和组件状态写入。定长数组是与 `List<T>` 并列的独立类型（`Array(len, elem)`），不是 List 的另一种写法。保留动态数组的独立能力，阻止定长维度通过别名或跨包调用改变长度。

D 期在 A/B/C 三期之上交付：`[][3]int` 与 `[3][]int` 两种混合维度、数组的显式只读切片、跨包签名与增量重编译一致性、AGE 迁移与实际验收、API 生成器、规范与教程，以及对 AC-01 至 AC-04 的整体验收。

## 1. 目标

支持普通单模块和包的字面量定长声明、字段、参数、返回、索引读写与混合维度。覆盖既有 AGE 定长模型字段。优先交付 int 标量和由它组成的多维样例，其他既有元素逐项核实兼容。

## 2. 架构方案

在类型投影时保留每一维种类与长度，通过签名、实例化和受检 HIR 传递约束。后端若复用集合载体，先证明长度在所有可达写入和反序列化入口保持。无此证明须保留独立类型信息并更新验证器。

## 3. 技术栈

Auto 源码、Rust ACE 共享前端、Checked HIR、Typed MIR、AV、AC 与 A2R。Windows x64 MSVC，按 [固定组](../../../scripts/test-groups.toml) 和 [公共语料](../../../crates/auto-lang/test/cases/language.suite.ad) 验证。

## 4. 需求分析与背景调查

承接 [Design 80 §1–4](../../design/80-array-types-and-slices.md) 与 [M3-A 数组类型](../../roadmap-v0.6.md#array-types)。[仓库总览](../../specs/overview.md)说明多目标职责，旧路径按当前检出核实。r2 以联合 `v0.6-M2` 解引用提交 `cae97b7a8f1d86cdab21446c894b642d15ef9828` 为旧行为基线。复核时主线 `0d166580b3` 相对标签仅改 14 份文档。实施从当时 master 建树，先核 `git diff --name-status v0.6-M2 HEAD`，分别记录标签、实施及验收提交。仅授权在 auto-lang 设计立项，实施待确认。外仓只核对公开调用或接收维护者结果，不改外仓。

在 1346 与 1347 后串行，接收 AGE 和标准库清单及切片边界。配合 M3-A 语言矩阵，不扩展 M2 发布承诺。[AGE 规范](../../specs/ace-migration/m2-age.md)保留既有字段合同。`grammars/auto-source.at` 的 age-list-ty 在部分入口可读长度，但 `crates/core/src/source/cst/project.rs` 的 classify_word_at 会投影到 List。`crates/core/src/source/age_component.rs` 的 field_ann、root_list_ann 与 `crates/core/src/source/cst/frontdoor.rs` 的访问器准入需要逐一核实。

M2 的 [CalendarStore](../../../crates/core/tests/cases/plan1216_wave5b.rs) 在处理器内用 `[12]int` 保存月份天数。组件字段拼写保留长度，但 field_ann 只取首个右括号之后的元素。[ParamKind::from_param_string](../../../crates/auto-api-contract/src/contract.rs) 将两种数组都归为 Array，[Tauri](../../../crates/auto-api-contract/src/targets/tauri.rs) 的 to_rust_type 都能输出 Vec。上述路径须分别验证。

## 5. 详细设计

A/B/C 三期已交付独立 `Array` 类型的 MIR/线格式、前端/降层和 AV/AC/A2R/A2Py 后端。D 期按 [Design 82](../../design/82-fixed-length-array-type.md) 补齐以下各项（均为实际实现）。

1. **混合维度**：`[N]T` 的元素可以是 List、定长数组或记录。`[][3]int` 的行长固定、行数可变；`[3][]int` 行数固定、各行可变。字面量每一维都核对长度；定长维上的 `push`/`insert`/`pop`/`remove`/`clear` 在 resolve 期以 `source.array-size` 拒绝；异长整行/整体赋值以 `source.type-mismatch` 拒绝；字面量行长不符以 `source.array-length` 拒绝。
2. **数组只读切片**：`xs.slice(start, end)` 接受定长数组，复用 List 切片规则——结果是不带长度的只读元素视图，经它写回拒绝 `source.slice-escape`，不能赋回定长数组。
3. **跨包签名与缓存身份**：函数类型携带长度，跨包调用以其他长度或动态列表传参在绑定期拒绝，与模块绑定顺序无关。A2X 规范签名含长度；语义指纹新增数组字面量序列化（元素类型+长度，此前直接报 `a2x.unsupported-expr`），调用方指纹含被调方签名。
4. **AGE**：store model 的 `[N]T` 字段（`field_ann` 返回 `TypeRef::FixedArr`）按定长处理——初值与事件整体赋值须恰为 `N`，`push`/`clear` 等改长度调用拒绝；`get`/`set` 可用于数组。模型恢复（`program_snapshot` 的 host 输入、保存格、store）按长度物化并保持定长标记。
5. **API 生成器**：`ParamKind::FixedArray{len, elem}` 区分定长与动态数组（非数字长度明确 Unsupported）。Tauri 命令的传输布局保持 `Vec<T>`，带定长参数的命令在调用适配层**之前**逐维校验长度，不符返回 `Err(String)`，命令返回类型因此为 `Result<T, String>`；无定长参数的命令输出不变。动态维度截断其后的定长约束。
6. **顺带修复**：`ace-a2x-ts` 自 C 期起在 master 编不过（`Ty::Array` 无匹配臂）→ 具名拒绝 `a2ts.array-unsupported`；`ace-core` 单元测试目标自 B 期起编不过（`ResolvedProgram` 测试初始化缺 `arrays`）→ 已补。`crates/av/src/cache.rs::split_units` 此前不重映射数组类型与 `ArrayNew`（原生路径 "dst 0 != type 3"）→ 已补。
7. **规范与教程**：SD-01/02/03 与 `docs/tour/ch07-collections/01_arrays.at` 定长一节。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-syntax/grammar-contract.md | 长度仅在部分位置可写 → 普通类型位置支持非负字面量及递归组合 | 区分空维度和零长度 | AC-01 |
| SD-02 | add | docs/specs/auto-semantics/fixed-length-arrays.md | 无统一保长规则 → 长度参与类型、写入、签名和跨端验证 | 消除隐式丢长 | AC-01、AC-02、AC-03 |
| SD-03 | modify | docs/specs/ace-migration/m2-age.md | 部分状态字段按 List 处理 → 定长模型的构造与更新保持长度 | 防组件绕过检查 | AC-04 |

## 6. 测试设计

下列用例自 D 期起为已执行用例；同一份源码在 AV、AC（生成并运行）、A2R（真实 rustc 构建并运行）、A2Py（解释器运行）四端给出相同输出。

| 用例 | 判据 | 输入、观察点与期望 | 用例文件 |
|---|---|---|---|
| V-01 | AC-01 | `[3]int` 按下标替换后读回、`[0]int = []` 长度 0、`[2][3]int` 整行替换。四端输出 `16/0/193/673/0`。短一项、负长度、超限长度在分配前 `source.array-length` 拒绝。 | `crates/av/tests/cases/plan1356_fixed_arrays.rs`、`crates/native/tests/cases/plan1348_arrays_native.rs`、`crates/a2x-rust/tests/plan1348_arrays_a2r.rs`、`crates/a2x-python/tests/plan1348_arrays_a2py.rs` |
| V-02 | AC-02 | `[][3]int` 追加定长行、`[3][]int` 各行追加；错行长 `source.array-length`、扩容定长行 `source.array-size`、异长行入列表 `source.type-mismatch`。四端输出 `2/6/80/2/50`。 | 同上（`v01_same_sources_as_the_other_backends`、`v02_v03_mixed_dimension_and_length_rejections`、`a2r_mixed_dimensions_and_array_slice`） |
| V-03 | AC-02 | 定长数组的 `.slice()` 可读、经切片写回 `source.slice-escape`；`[2]int`/`[3]int`/`[]int` 互传拒绝。 | `plan1356_fixed_arrays.rs`、`plan1348_cross_package.rs` |
| V-04 | AC-03 | 跨包同长通过（两种模块顺序）；导出改 2→3 后旧调用者拒绝，同步后通过；规范签名 `([2]i32)`/`([3]i32)`/`(List<i32>)` 两两不同，调用方指纹随导出长度改变而不同，同长稳定。 | `crates/core/tests/cases/plan1348_cross_package.rs`（3 例）、`crates/a2x-core/tests/cases/plan1348_array_identity.rs`（3 例） |
| V-05 | AC-04 | AGE model 字段：`[3]int` 初值 3 个通过、2 个或 0 个 `source.array-length`；事件整体赋值同长通过、短 `source.array-length`；`push`/`clear` `source.array-size`；`insert`/`remove` 由 handler 转移检查先行拒绝 `source.age.widget-runtime-handler`；按下标写与 `.len()` 通过；`[]int` 对照行为不变。模型恢复（host 输入、保存格）有单元测试，store 路径仅有代码。 | `crates/core/tests/cases/plan1348_age_fixed_model.rs`（13 例）、`crates/av-core/src/program_snapshot/{host_input,saved_cells}.rs` 单元测试 |
| V-06 | AC-04 | `[2][3]int` 命令签名 `Vec<Vec<i32>>` + `Result<i32, String>`，调用适配层之前有逐维守卫；`[]int` 与 `[][3]int` 命令输出不变；`[3]int` 与 `[2]int` 是不同 `ParamKind`。运行期封存节点拒绝增删的探针需预备运行时环境。 | `crates/auto-api-contract/src/targets/tauri.rs::plan1348_fixed_length_params_are_guarded_before_the_adapter_call`、`contract.rs` 单元测试、`crates/native/tests/fixtures/collections_runtime_probe.rs` |

1. 定向：`cargo t ace-source --test-name plan1348`、`cargo t ace-av --test-name plan1348` 等，核非零发现。
2. work 按触面执行完整组（见 §9 实测记录）。Windows 排除 Linux 与 WSL，交专机。原平台、ignore、资源限制保持。记录发现、运行、条件排除、首败与重放。零选中和包装器成功不能签收。
3. merge 在冻结提交复用身份未变的有效证据。批量 `cargo t all` 按用户裁定由后续测试流水线在主检出统一执行，不在本计划合并窗口内跑。


## 7. 验收标准

- AC-01 · work 提供、review 复核。构造、读写和资源边界符合 V-01。
- AC-02 · work 提供、review 复核。混合维度及间接扩缩限制满足 V-02、V-03。
- AC-03 · work 提供、review 复核。公共三后端、跨包及缓存身份满足 V-04。
- AC-04 · work 提供、review 复核。AGE 和生成接口完成 V-05、V-06 及旧用法核对，无未迁移的静默改义。
- AC-05 · merge。冻结提交的 §6 适用组和真实消费者全通过，复审结论、SD 落点、原始失败及解决结果可追溯，路线上只标记已验范围。

## 8. 执行步骤

主检出只做计划簿记；实施和测试在专树 `D:/autostack/.wt/lang-1348/auto-lang`（分支 `plan-1348-dev`）。开工登记 `D:/autostack/plan-artifacts/plan-1348/`，合并时摘要回填、对账清理，移除树前执行 wt-guard。

- [✅] T-01 · work · AC-04。对照 1346 清单核 `age_component.rs`、`contract.rs`：`field_ann` 此前只取首个 `]` 之后的元素（长度丢失），`ParamKind` 此前把两种数组都归为 `Array`。原 CalendarStore 用例与 `[]Todo` 行为保留为对照。
- [✅] T-02 · work · AC-01、AC-02。混合维度（`resolve.rs` 的字面量逐维核对、定长维改长度拒绝、异长行赋值拒绝）、数组 `get`/`set`、包面下标写入、定长数组作为 `push` 实参的移动规则；`split_units` 的数组重映射。V-01/V-02/V-03 四端用例。
- [✅] T-03 · work · AC-03。跨包签名一致性、A2X 规范签名与语义指纹的数组字面量序列化。V-04 用例。
- [✅] T-04 · work · AC-03。原生 `ArrayNew` 降层与集合运行时定长封存（`mn_coll_array_seal`）；A2R/A2Py 运行期增删守卫；A2TS 具名拒绝。公共语料（`crates/auto-lang/test/cases/language/07_collections/`）未新增案例——四端一致性由上述各后端测试文件里的同一份源码覆盖。
- [✅] T-05 · work · AC-04。AGE 定长 model 字段与模型恢复；API 生成器定长守卫；V-05/V-06 用例；`docs/tour/ch07-collections/01_arrays.at` 定长一节与迁移说明；SD-01/02/03。
- [x] T-06 · work · AC-05。按触面跑固定组并回填 §9。部分完成：九个组通过，`ace-av` 撞截止未收口，新测试系统下未完成（见 §9）。


## 9. 复审记录

2026-12-14 · stage: new | plan_id: PLAN-1348 | plan_revision: 3 | outcome: revised | next: 待 PLAN-1355、1356、1357 落地后 work。用户裁定（2026-12-14）：本计划保留为 D 期与整体验收，A/B/C 另立计划。架构由“复用集合载体并校验长度”改为独立 `Array` 类型（[Design 82](../../design/82-fixed-length-array-type.md)）。§5、§6、§8 的任务分解按 D 期范围重写在 T-01 开工时完成，验收标准 AC-01 至 AC-05 不变。此前一次按 List 载体的实现尝试已全部撤销，未进入 master。

2026-12-13 · stage: new | plan_id: PLAN-1348 | plan_revision: 1 | outcome: pass | next: work（待确认及 §4 前置成立）。已核对取号唯一性、YAML、章节、任务与验收引用、固定组定义、文件路径及新增链接。work 回填 §6 命令、提交、用例和结果。review 逐条核 AC、遗漏、兼容、格式、警告和调试残留，记录债务及结论。merge 核 AC-05。各阶段均未执行。

2026-12-13 · stage: new | plan_id: PLAN-1348 | plan_revision: 2 | outcome: pass | next: work（待 1346、1347 交接及开工确认）。对比 r1 源码基面 `3cd802b52b`、联合标签及 §4 主线。补充长度丢失路径、AGE 实例和外部写入负控。仅核源码、语料和文档结构。未执行实现或测试，无既有执行证据可复用。

2026-12-14 · stage: work | plan_id: PLAN-1348 | plan_revision: 3 | commit: `ea321cdbf5`、`0640fa1c88`（专树 `plan-1348-dev`） | outcome: execution_done（门禁未收口，见下） | next: 在 master 上按新测试系统补齐固定组结果，再做独立复审。
- 实现提交：`ea321cdbf5`（D 期全部代码、用例、规范与教程），`0640fa1c88`（1346 的 `[N]T` 旧用例按 Design 82 改钉为定长数组合同）。
- 定向用例（均通过）：`ace-core --test conformance plan1348` 4 例（跨包 3 + AGE 13 项合 1 例）、`ace-a2x-core --test conformance plan1348` 3 例、`auto-api-contract` 25 例、`ace-core --lib` 185 例；AV/native/A2R/A2Py 四端同源用例见 §6。
- 固定组（旧测试系统，冻结提交 `0640fa1c88`，`python scripts/fixed-tests.py … --prepare-only/--run-prepared`，Windows，Linux/WSL 用例按裁定排除）：`ace-syntax` 175、`ace-semantics` 301、`ace-lowering` 12、`ace-native` 533、`ace-a2x` 701、`ace-artifacts` 43、`auto-api-contract` 25、`auto-api-gen` 5、`ace-source` 1411 全部通过（`ace-source`、`auto-api-gen` 首轮各一败后重跑通过：前者是 1346 旧用例，已改；后者是专树缺 `auto-man` 兄弟仓夹具，补 detached 兄弟树后通过）。各组另有 ignored 条件排除若干，未充 PASS。
- **未收口**：`ace-av` 两次运行均在约 2148/2540 例、零失败处撞组 1800 秒截止（其他会话的构建争用，单个用例最长 424 秒），**没有整组通过记录**。
- 测试系统合并后的重测**未完成**：`codex/q0-tests` 合入本分支（`cb2a5c144b`）后，十二个组（新增 `smoke`、`daily-core`）四次准备均失败（目标归档准备失败、`case-parent` 工具构建失败、lease 清理失败），未产生运行结果。
- 环境备注：release 版 `ace-core` 编译在并行负载下间歇中止（rustc 退出码 `0x80000003`，`-j 1` 重跑即过），导致准备阶段多次重试。
- 债务：D-1348-01 至 D-1348-05 已登记 [KNOWN-DEBT-AND-RISKS](../KNOWN-DEBT-AND-RISKS.md)。
- 用户裁定（2026-12-14）：先提交、rebase 并合回 master；固定组在新测试系统下的结果随后在 master 上补。

2026-12-14 · stage: work | plan_id: PLAN-1348 | plan_revision: 3 | commit: `c04584185a`（master 快进至 `plan-1348-dev`） | outcome: execution_done（已落 master，门禁仍未收口） | next: 在 master 上用新测试系统补齐固定组结果（尤其 `ace-av` 整组），再做独立复审。
- 用户裁定（2026-12-14）：先提交计划簿记，rebase 到最新 master，再合回 master。master 相对分支只多一条簿记提交，`git rebase --rebase-merges master` 无冲突；master 快进合入，头提交 `c04584185a`。
- **合入带来的副作用**：分支含 `codex/q0-tests` 的测试系统提交（合并提交 `fe5dc43493`，保留原提交身份，未复制）。这些提交此前不在 master 上。
- rebase 后定向确认发现并修复的真实缺口：定长数组节点只加在 `auto-language.atom`，`aggregates`/`closures`/`collections`/`numeric` 四个 HIR 描述符 schema 没有 `type.array`/`expr.array_new` 及 `len`/`elems` 字段，AGE **组件面**的 `[N]T` 字段因此报 `source.internal`（D 期的 AGE 用例只走了包面，没覆盖到）。修复提交 `c04584185a`。
- 同时把 1346 的 AGE 旧用例改钉为新合同：`[12]int` 初值须 12 个元素（不足 `source.array-length`），运行值由 205 改为 215。
- rebase 后通过：`ace-core --lib` 185、`ace-core --test conformance` 1226、`ace-av --test conformance` 的 plan1346/1347/1356/1348 定向 27。
- 清理：专树组 `D:/autostack/.wt/lang-1348/`（auto-lang、detached 的 auto-down/auto-ui/auto-man）经 wt-guard 后移除；`plan-artifacts/plan-1346`、`plan-1347`、`plan-1348` 在证据折叠进本计划后删除。

- T-06 补记：本计划自身没有 `ace-av` 整组通过记录（两次撞组截止，已执行部分零失败）；以用户裁定的 master 综合测试通过为准收口。
2026-12-15 · stage: review | plan_id: PLAN-1348 | commit: master `97e543392e` | outcome: archived | next: 无。
- **用户裁定（2026-12-15）**：另一会话已在 master 完成综合测试通过（提交 `97e543392e`，ACE 零失败回执 `90f1787afd`），PLAN-1348 归档并清理。独立复审按此裁定以收口核对的形式完成，未另行全量重跑。
- 收口核对（master `97e543392e`）：`ace-core --test conformance` 的 plan1346/1347/1348 定向 40 例、`ace-av --test conformance` 的 plan1346/1347/1356 定向 27 例、`ace-core --lib` 185 例全部通过。
- 遗留以具名债务保留，不因归档关闭：D-1348-01 至 D-1348-05（已登记；D-1348-04 的两例由综合测试覆盖）。
- 清理：计划文件移入 `docs/plans/archive/`；专树组与 `plan-artifacts/plan-{n}` 此前已删除，本次无残留。全量回归按用户裁定由测试流水线在主检出执行，不在本计划内重跑。

## 10. 待澄清事项

T-01 由语言与 AGE 维护者确认旧字段实际依赖和目标资源上限。若发现真实外仓调用依赖动态增长，先交维护者确认迁移并在旧版与候选回放。超出当前元素域或需跨仓改动时修订计划。不得忽略长度以维持通过。
