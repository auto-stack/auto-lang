---
plan_id: PLAN-1346
status: drafting
feature_name: dynamic-array-type-syntax
author: [Codex]
created_at: 2026-12-13
updated_at: 2026-12-13
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-syntax/grammar-contract.md, docs/specs/ace-migration/m2-modules.md]
new_spec_components: []
touched_goals: [GOAL-001, GOAL-003]
affects: [auto-syntax, ace-migration, auto-semantics, auto-av, auto-ac]
current_step: 0
total_steps: 5
---

# [PLAN-1346] 动态数组 `[]T` 与内建 `List<T>` 统一

## 0. 变更摘要

建议作为联合 M2 打标后的首个语言语法变更。先保留旧程序行为，再在普通 Auto 的类型位置开放递归 `[]T`。继续支持 `List<T>`，不更换存储和 ABI。

## 1. 目标

普通单模块、跨文件包能用 `[][]int` 表达不等长的行，能在同一程序混用两种拼写。复验已有 AGE、标准库和生成接口。给 1347 留下借用清单，给 1348 留下长度清单。

## 2. 架构方案

文法在类型位置递归读取空方括号，CST 保留源范围。投影层将每个动态维度构造为现有内建 List 类型引用，经包绑定、类型驻留、实例化进入同一受检程序。表达式、构造器和运行时继续走现有实现。

## 3. 技术栈

Auto 源码、Rust ACE 共享前端、Checked HIR、Typed MIR、AV、AC 与 A2R。Windows x64 MSVC，按 [固定组](../../scripts/test-groups.toml) 和 [公共语料](../../crates/auto-lang/test/cases/language.suite.ad) 验证。

## 4. 需求分析与背景调查

承接 [Design 80 §1–4](../design/80-array-types-and-slices.md) 与 [M3-A 数组类型](../roadmap-v0.6.md#array-types)。[仓库总览](../specs/overview.md)说明多目标职责，旧路径按当前检出核实。起草源码基面 `3cd802b52b`，开工重新核对联合 `v0.6-M2` 指向及后续变更。仅授权在 auto-lang 设计立项，实施待确认。外仓只核对公开调用或接收维护者结果，不改外仓。

前置为 1336、1337 联合签收且 `v0.6-M2` 可回读。已有 `v0.6-ACE-M2` 仅覆盖阶段签收。与 1338 共享既有 List 移动用例，不改其预期，重叠写入串行。

[普通包](../specs/ace-migration/m2-modules.md)已有返回列表拼写。[文法规范](../specs/auto-syntax/grammar-contract.md)记载部分参数不接收此拼写。[组件回归](../../crates/av/tests/cases/plan105_list_handlers.rs)依赖 `[]Todo` 追加。[AAC 实例](../../aac/syntax/syntax_smoke.at) 的 `build_gcand` 含多处嵌套 List。`stdlib/auto/file.at` 的 read_bytes 与 write_bytes 方向不同，需区分现行装配接口、旧声明和实际生成的宿主借用。

## 5. 详细设计

1. 先列单模块、包、AGE、标准库与 API 生成器的输入位置、旧类型身份、写入和调用后是否可读。按拥有数组、参数借用、真实视图、历史未启用、未知分类。真实视图或未知不能直接改义，按 §10 处理。
2. 普通入口覆盖局部、字段、参数、返回及现有支持的泛型实参。`[]List<int>`、`List<[]int>` 与 `[][]int` 同型。覆盖类型参数 T、限定名和已有存储位 str 规则。元素是否合法沿用同位置内建 List 检查。类型名解析不得被同名用户符号截获。按原深度限制给出带位置的错误。
3. 字面量 `[]` 按期望类型推导，无上下文行为保持。保留索引、Python 切片、运算符方法限制和旧 `List<T>.new()`。`[N]T` 单独识别并保留旧合同。保持 AGE 已支持能力，不给旧入口新增长度语义。诊断保留原拼写，公开生成器默认输出仍兼容原工具。
4. 验证跨包签名、泛型实例数、缓存失效及重新加载。保留既有 .move/.view、复制和释放规则。本期不改标准库公开签名。教程仅示范实测范围，AAC 主体暂不换写，不加入切片、定长检查或新构造语法。

merge 按本期实测范围更新 Design 80 §3、M3-A 对应行及语言矩阵，独立记录尚未支持的情形。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-syntax/grammar-contract.md | 部分入口限制 → 普通类型位置递归接收 `[]T`，表达式与特殊声明限制保留 | 统一类型文法 | AC-02 |
| SD-02 | modify | docs/specs/ace-migration/m2-modules.md | 局部支持列表拼写 → 两种写法跨模块同型、混用及所有权一致 | 保持调用合同 | AC-01、AC-03、AC-04 |

## 6. 测试设计

下列用例及命令均未执行。work 在 T-01 登记实际入口和新增夹具，用同一源码、独立预期比对 AV、AC 生成并运行的程序、A2R 经 rustc 构建并运行的程序。拒绝例记录首个诊断、源码位置和是否到达下游。review 独立重放区分性反例。

| 用例 | 判据 | 输入、观察点与期望 |
|---|---|---|
| V-01 | AC-01 | 用同一批旧源码在标签基线和候选比较 file.at、现役对应接口、AGE Todo 和 API 映射。对比写后再读、追加结果、签名、读写方向与诊断。仅生成 Rust 引用不能证明 Auto 是视图。 |
| V-02 | AC-02 | 新增单模块和包内声明，混用四种二维写法及 `[]mod.Record`。带类型的空外层追加 [1,2] 与 [7]，断言行长 2、1 和第二行首值 7。空行单独覆盖。 |
| V-03 | AC-02 | 缺元素类型、括号未闭合、嵌套超限及错元素拒绝。对照旧 `[]`、`a[i]`、Python 冒号、AGE 定长字段、运算符方法反例，冻结原适用诊断。 |
| V-04 | AC-03 | 跨模块传入、返回和泛型调用交叉替换拼写。检查绑定与实例表只产生一个同类型实例。仅换写后增量与干净构建结果相同，改变内层 int 为 bool 必须重检并拒绝不匹配。 |
| V-05 | AC-03 | 同源 List 合法借用后再读、显式移动后非法使用、退出清理逐项对照 `[]T`。检查实际所有权阶段、释放次数和输出，不能靠新增 clone 通过。 |
| V-06 | AC-04 | 按 build_gcand 参数形状做小型包对照，不写回 AAC。旧种子可继续构建原输入，新编译器可编译换写样例。新语法在历史种子上的差异具名记录，不据此切换种子。 |

1. `cargo t --list` 核组。定向用 `cargo t ace-source --test-name plan1346`（新增用例注册后），核非零发现。其他组按同法或原入口重放。
2. work 按触面执行完整组 `cargo t ace-syntax ace-source ace-semantics ace-lowering ace-av ace-native ace-a2x`。公共语料运行 `cargo t case-av-language-parity case-ac-language-parity case-a2r-language-parity`，逐格核实选择、实际产物与断言。未接入的新增案例须补注册。先用 `cargo run --offline -p ace-aac-syntax-conformance --bin prepare-native -- D:/autostack/plan-artifacts/plan-1346/aac-native` 制备并将 `AAC1046_NATIVE_DIR` 指向该目录。另跑 `cargo t auto-api-contract ace-stdlib ace-aac-syntax` 并用相同种子重放选定 AAC 构建输入，记录工具与模块清单。
3. merge 在冻结提交执行上述适用并集，按实际触面补组。Windows 排除 Linux 与 WSL，交专机。原平台、ignore、资源限制保持。记录发现、运行、条件排除、首败与重放，分列准备、发现、运行、清理与总耗时。零选中和包装器成功不能签收。批量 `cargo t all` 按主检出里程碑和编号规则另判。

## 7. 验收标准

- AC-01 · work 提供、review 复核。旧接口全部有分类和基线，未静默改变借用、写回或 ABI。V-01。
- AC-02 · work 提供、review 复核。单模块和包各类型位置、嵌套与合法及非法对照通过。V-02、V-03。
- AC-03 · work 提供、review 复核。跨包同型、缓存一致，三后端值与所有权对照通过。V-04、V-05。
- AC-04 · work 提供、review 复核。AGE、AAC 样例和教程验证，输出 1347、1348 的逐项清单。V-01、V-06。
- AC-05 · merge。冻结提交的 §6 适用组和真实消费者全通过，复审结论、SD 落点、原始失败及解决结果可追溯，路线上只标记已验范围。

## 8. 执行步骤

获准后用 `codex/plan-1346-dev` 和 `C:/Users/zhaop/.codex/worktrees/lang-1346/auto-lang`，按桌面约定关联会话。主检出只做计划簿记。禁止链接，实施和测试在专树。开工登记 `D:/autostack/plan-artifacts/plan-1346/`，按仓规合并时摘要回填、对账清理，移除树前执行 wt-guard。任务跟踪器如可用按原 ID 登记。

- [ ] T-01 · work · 前置见 §4 · AC-01、AC-04。核 `grammars/auto-source.at`、`stdlib/auto/file.at`、`crates/auto-api-contract/src/contract.rs`、`crates/core/src/source/age_component.rs` 及实际调用，按 §6.1 建表并重放 V-01、V-06 基线。
- [ ] T-02 · work · 依赖 T-01 · AC-02。在 `crates/core/tests/cases/` 新增 plan1346 用例并在 `crates/core/tests/conformance.rs` 注册，扩充 `grammars/auto-source.at` 类型分支及 `crates/core/src/source/cst/project.rs` 的 classify_storage_word，按 §6.1–2 验 V-02、V-03。
- [ ] T-03 · work · 依赖 T-02 · AC-03。核 `crates/core/src/source/packages/binding.rs`、`crates/core/src/source/type_interner.rs` 与 `crates/core/src/source/resolve.rs` 的 intern_list，补混用、跨包重编与所有权 V-04、V-05，执行 §6.2。
- [ ] T-04 · work · 依赖 T-03 · AC-01、AC-03。核 `crates/core/src/source/cst/frontdoor.rs`、`crates/core/src/source/age_component.rs`、`crates/a2x-rust/src/lower_coll.rs`。在公共语料注册两种拼写并用 §6.2 复验 V-01 至 V-05。
- [ ] T-05 · work · 依赖 T-04 · AC-04。用 §6.2 复验 V-06 及 `docs/tour/ch07-collections/01_arrays.at` 可运行示例，更新教程并回填 §9 和两份接口清单。

## 9. 复审记录

2026-12-13 · stage: new | plan_id: PLAN-1346 | plan_revision: 1 | outcome: pass | next: work（待确认及 §4 前置成立）。已核对取号唯一性、YAML、章节、任务与验收引用、固定组定义、文件路径及新增链接。work 回填 §6 命令、提交、用例和结果。review 逐条核 AC、遗漏、兼容、格式、警告和调试残留，记录债务及结论。merge 核 AC-05。各阶段均未执行。

## 10. 待澄清事项

若 V-01 发现现行 `[]T` 确为视图或存在未分类调用，work 给出最小复现及受影响接口。语言维护者先确认保留旧行为的迁移顺序，必要时调整 1347 前置并修订两计划。受影响入口在此之前不得切换，AC-01 不关闭。
