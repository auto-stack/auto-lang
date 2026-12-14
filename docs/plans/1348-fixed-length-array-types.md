---
plan_id: PLAN-1348
status: executing
feature_name: fixed-length-array-types
author: [Codex]
created_at: 2026-12-13
updated_at: 2026-12-13
plan_revision: 3
supersedes_spec_components: [docs/specs/auto-syntax/grammar-contract.md, docs/specs/ace-migration/m2-age.md]
new_spec_components: [docs/specs/auto-semantics/fixed-length-arrays.md]
touched_goals: [GOAL-001, GOAL-003]
affects: [auto-syntax, auto-semantics, ace-migration, auto-av, auto-ac]
current_step: 0
total_steps: 5
---

# [PLAN-1348] 定长数组 `[N]T` 与混合维度的长度校验 · D 期与整体验收

> **r3（2026-12-14 用户裁定）**：本计划按 [Design 82](../design/82-fixed-length-array-type.md) 修订为四期中的 **D 期与最终整体验收**。A、B、C 三期分别是 [PLAN-1355](1355-array-type-mir-and-wire.md)（MIR、`ArrayNew` 与线格式）、[PLAN-1356](1356-array-type-frontend-and-lowering.md)（前端、HIR、降层与 AV）、[PLAN-1357](1357-array-type-codegen-backends.md)（AC、A2R、A2Py）。本计划保持未完成状态直到 D 期验收通过；路线图与 Q0（[PLAN-1352](1352-q0-test-cost-baseline.md)）以本计划完成为前置的条件不变。下方 AC-01 至 AC-04 的验收范围不缩减：其中已由 A/B/C 三期交付的部分在 D 期做跨期整体验收，其余（混合维度、数组切片、AGE 与生成器）在 D 期实施。

## 0. 变更摘要

让长度参与类型检查、跨模块签名和组件状态写入。定长数组是与 `List<T>` 并列的独立类型（`Array(len, elem)`），不是 List 的另一种写法。保留动态数组的独立能力，阻止定长维度通过别名或跨包调用改变长度。

D 期在 A/B/C 三期之上交付：`[][3]int` 与 `[3][]int` 两种混合维度、数组的显式只读切片、跨包签名与增量重编译一致性、AGE 迁移与实际验收、API 生成器、规范与教程，以及对 AC-01 至 AC-04 的整体验收。

## 1. 目标

支持普通单模块和包的字面量定长声明、字段、参数、返回、索引读写与混合维度。覆盖既有 AGE 定长模型字段。优先交付 int 标量和由它组成的多维样例，其他既有元素逐项核实兼容。

## 2. 架构方案

在类型投影时保留每一维种类与长度，通过签名、实例化和受检 HIR 传递约束。后端若复用集合载体，先证明长度在所有可达写入和反序列化入口保持。无此证明须保留独立类型信息并更新验证器。

## 3. 技术栈

Auto 源码、Rust ACE 共享前端、Checked HIR、Typed MIR、AV、AC 与 A2R。Windows x64 MSVC，按 [固定组](../../scripts/test-groups.toml) 和 [公共语料](../../crates/auto-lang/test/cases/language.suite.ad) 验证。

## 4. 需求分析与背景调查

承接 [Design 80 §1–4](../design/80-array-types-and-slices.md) 与 [M3-A 数组类型](../roadmap-v0.6.md#array-types)。[仓库总览](../specs/overview.md)说明多目标职责，旧路径按当前检出核实。r2 以联合 `v0.6-M2` 解引用提交 `cae97b7a8f1d86cdab21446c894b642d15ef9828` 为旧行为基线。复核时主线 `0d166580b3` 相对标签仅改 14 份文档。实施从当时 master 建树，先核 `git diff --name-status v0.6-M2 HEAD`，分别记录标签、实施及验收提交。仅授权在 auto-lang 设计立项，实施待确认。外仓只核对公开调用或接收维护者结果，不改外仓。

在 1346 与 1347 后串行，接收 AGE 和标准库清单及切片边界。配合 M3-A 语言矩阵，不扩展 M2 发布承诺。[AGE 规范](../specs/ace-migration/m2-age.md)保留既有字段合同。`grammars/auto-source.at` 的 age-list-ty 在部分入口可读长度，但 `crates/core/src/source/cst/project.rs` 的 classify_word_at 会投影到 List。`crates/core/src/source/age_component.rs` 的 field_ann、root_list_ann 与 `crates/core/src/source/cst/frontdoor.rs` 的访问器准入需要逐一核实。

M2 的 [CalendarStore](../../crates/core/tests/cases/plan1216_wave5b.rs) 在处理器内用 `[12]int` 保存月份天数。组件字段拼写保留长度，但 field_ann 只取首个右括号之后的元素。[ParamKind::from_param_string](../../crates/auto-api-contract/src/contract.rs) 将两种数组都归为 Array，[Tauri](../../crates/auto-api-contract/src/targets/tauri.rs) 的 to_rust_type 都能输出 Vec。上述路径须分别验证。

## 5. 详细设计

1. 首批 N 是非负整数字面量，含 0。按现有目标、元素和嵌套资源预算检查长度、维度乘积与布局溢出，失败先诊断，禁止按未验证长度分配。不增常量泛型、隐式补零、截断、自动扩容或布局承诺。
2. 明确上下文时用等长字面量构造，显式同型初始化、整体赋值、参数及返回必须所有维度一致。无类型上下文沿用原推导。允许可变绑定的合法下标替换。定长维度不能 push、pop 或经任何可扩缩接口写入。维度是动态时继续允许。无隐式 List 互转，首批不增定长到 Slice 的转换。
3. 持久签名、缓存键、类型比较和诊断都要区分 N。识别旧 AGE、生成器和包调用中依赖长度丢失的写法。先以等价动态拼写迁移经确认的变长用法并给出复现，外仓通过维护者交接。未适配的合法调用阻止切换。保留已有独立的 AGE 视图能力边界。

4. 将长度约束随声明传到实际写入点，不能从首个元素或传输容器反推。对已支持的外部输入先逐维校验再提交，未支持的形态在生成或绑定时明确拒绝。保持既有传输布局。若核实需扩展公开协议，按 §10 处理。

merge 按本期实测范围更新 Design 80 §3、M3-A 对应行及语言矩阵，独立记录尚未支持的情形。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-syntax/grammar-contract.md | 长度仅在部分位置可写 → 普通类型位置支持非负字面量及递归组合 | 区分空维度和零长度 | AC-01 |
| SD-02 | add | docs/specs/auto-semantics/fixed-length-arrays.md | 无统一保长规则 → 长度参与类型、写入、签名和跨端验证 | 消除隐式丢长 | AC-01、AC-02、AC-03 |
| SD-03 | modify | docs/specs/ace-migration/m2-age.md | 部分状态字段按 List 处理 → 定长模型的构造与更新保持长度 | 防组件绕过检查 | AC-04 |

## 6. 测试设计

下列用例及命令均未执行。work 在 T-01 登记实际入口和新增夹具，用同一源码、独立预期比对 AV、AC 生成并运行的程序、A2R 经 rustc 构建并运行的程序。拒绝例记录首个诊断、源码位置和是否到达下游。review 独立重放区分性反例。

| 用例 | 判据 | 输入、观察点与期望 |
|---|---|---|
| V-01 | AC-01 | [0]int = [] 长度 0，读 0 受控失败。[3]int = [1,2,3] 替换索引 1 为 9，读回 9。短一项、长一项、负长度、超限长度与嵌套乘积溢出在分配前受控拒绝。 |
| V-02 | AC-02 | [2][3]int 正确行列读取，错行长和 [3][2]int 互传拒绝。[][3]int 可追加三元行，不能追加二元行或扩容已有定长行。[3][]int 的三行可各自追加，不能追加第四行。 |
| V-03 | AC-02 | 直接与经跨包参数、泛型、别名、字段的扩缩、整体异长赋值及混入动态类型拒绝。对照两个不同长度的同元素实例与动态数组，确保类型不合并。拒绝借道 Slice 写回。 |
| V-04 | AC-03 | 只改导出长度 2 为 3，旧调用者增量重编同冷编拒绝。同步改调用者后通过。实跑三端，核值、行长、索引越界和内层动态存储释放。构造错误签名或旧缓存验证拒绝或失效重建。 |
| V-05 | AC-04 | AGE 初值、事件写、模型恢复分别测试合法同长和非法异长。失败前后比较原状态，不能部分写入。原 []Todo 增长、访问器与未开放定长访问器按原行为对照。核对 API 生成器长度信息和旧调用。 |
| V-06 | AC-04 | 沿原 CalendarStore 用例保留编译正例，另加少一个月份的拒绝例。对已接通的生成入口并列传入 `[2]int`、`[3]int` 与 `[]int`，相同两元素输入只允许第一和第三种。嵌套时用第二行少一项检验逐行约束。拒绝时处理器无副作用，旧状态未变。核实际生成代码和接收结果，未支持的入口记录原拒绝，不算运行通过。 |

1. `cargo t --list` 核组。定向用 `cargo t ace-source --test-name plan1348`（新增用例注册后），核非零发现。其他组按同法或原入口重放。
2. work 按触面执行完整组 `cargo t ace-syntax ace-source ace-semantics ace-lowering ace-av ace-native ace-a2x auto-api-contract`。公共语料运行 `cargo t case-av-language-parity case-ac-language-parity case-a2r-language-parity`，逐格核实选择、实际产物与断言。未接入的新增案例须补注册。签名或序列化改动补 `cargo t ace-artifacts`。外仓实窗与生成工程由对应维护者提供结果。
3. merge 在冻结提交执行上述适用并集，按实际触面补组。Windows 排除 Linux 与 WSL，交专机。原平台、ignore、资源限制保持。记录发现、运行、条件排除、首败与重放，分列准备、发现、运行、清理与总耗时。零选中和包装器成功不能签收。批量 `cargo t all` 按主检出里程碑和编号规则另判。

## 7. 验收标准

- AC-01 · work 提供、review 复核。构造、读写和资源边界符合 V-01。
- AC-02 · work 提供、review 复核。混合维度及间接扩缩限制满足 V-02、V-03。
- AC-03 · work 提供、review 复核。公共三后端、跨包及缓存身份满足 V-04。
- AC-04 · work 提供、review 复核。AGE 和生成接口完成 V-05、V-06 及旧用法核对，无未迁移的静默改义。
- AC-05 · merge。冻结提交的 §6 适用组和真实消费者全通过，复审结论、SD 落点、原始失败及解决结果可追溯，路线上只标记已验范围。

## 8. 执行步骤

获准后用 `codex/plan-1348-dev` 和 `C:/Users/zhaop/.codex/worktrees/lang-1348/auto-lang`，按桌面约定关联会话。主检出只做计划簿记。禁止链接，实施和测试在专树。开工登记 `D:/autostack/plan-artifacts/plan-1348/`，按仓规合并时摘要回填、对账清理，移除树前执行 wt-guard。任务跟踪器如可用按原 ID 登记。

- [ ] T-01 · work · 前置见 §4 · AC-04。按 §6.1 对照 1346 清单，查 `crates/core/src/source/age_component.rs`、`crates/auto-api-contract/src/contract.rs` 和 1347 边界，重放 V-05、V-06 的既有输入 并冻结原用例、输入预算及受影响消费者。
- [ ] T-02 · work · 依赖 T-01 · AC-01。调整 `grammars/auto-source.at`、`crates/core/src/source/cst/project.rs` 与 `crates/core/src/source/ast.rs`。在 `crates/core/tests/cases/` 新增 plan1348 并在 `crates/core/tests/conformance.rs` 注册，用 §6.1 验 V-01。
- [ ] T-03 · work · 依赖 T-02 · AC-02、AC-03。核 `crates/core/src/source/type_interner.rs`、`crates/core/src/source/resolve.rs`、`crates/core/src/source/packages/binding.rs`，接通声明与赋值、泛型、签名和缓存。执行 §6.2 的 V-02 至 V-04。
- [ ] T-04 · work · 依赖 T-03 · AC-03。核 `crates/av-core/src/mir_verify/`、`crates/native/src/collections_lower.rs`、`crates/a2x-rust/src/lower_coll.rs`。按 §6.2 补 `crates/auto-lang/test/cases/language/07_collections/` 公共输入和 V-01 至 V-04 三端结果。
- [ ] T-05 · work · 依赖 T-04 · AC-04。核 field_ann、root_list_ann、`crates/core/src/source/cst/frontdoor.rs` 与 `crates/auto-api-contract/src/targets/tauri.rs` 及实际接收入口，复验 §6.2 的 V-05、V-06，补 `docs/tour/ch07-collections/01_arrays.at` 显式定长例及迁移说明。

## 9. 复审记录

2026-12-14 · stage: new | plan_id: PLAN-1348 | plan_revision: 3 | outcome: revised | next: 待 PLAN-1355、1356、1357 落地后 work。用户裁定（2026-12-14）：本计划保留为 D 期与整体验收，A/B/C 另立计划。架构由“复用集合载体并校验长度”改为独立 `Array` 类型（[Design 82](../design/82-fixed-length-array-type.md)）。§5、§6、§8 的任务分解按 D 期范围重写在 T-01 开工时完成，验收标准 AC-01 至 AC-05 不变。此前一次按 List 载体的实现尝试已全部撤销，未进入 master。

2026-12-13 · stage: new | plan_id: PLAN-1348 | plan_revision: 1 | outcome: pass | next: work（待确认及 §4 前置成立）。已核对取号唯一性、YAML、章节、任务与验收引用、固定组定义、文件路径及新增链接。work 回填 §6 命令、提交、用例和结果。review 逐条核 AC、遗漏、兼容、格式、警告和调试残留，记录债务及结论。merge 核 AC-05。各阶段均未执行。

2026-12-13 · stage: new | plan_id: PLAN-1348 | plan_revision: 2 | outcome: pass | next: work（待 1346、1347 交接及开工确认）。对比 r1 源码基面 `3cd802b52b`、联合标签及 §4 主线。补充长度丢失路径、AGE 实例和外部写入负控。仅核源码、语料和文档结构。未执行实现或测试，无既有执行证据可复用。

## 10. 待澄清事项

T-01 由语言与 AGE 维护者确认旧字段实际依赖和目标资源上限。若发现真实外仓调用依赖动态增长，先交维护者确认迁移并在旧版与候选回放。超出当前元素域或需跨仓改动时修订计划。不得忽略长度以维持通过。
