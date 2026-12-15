---
plan_id: PLAN-1346
status: archived
feature_name: dynamic-array-type-syntax
author: [Codex]
created_at: 2026-12-13
updated_at: 2026-12-15
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-syntax/grammar-contract.md, docs/specs/ace-migration/m2-modules.md]
new_spec_components: []
touched_goals: [GOAL-001, GOAL-003]
affects: [auto-syntax, ace-migration, auto-semantics, auto-av, auto-ac]
current_step: 4
total_steps: 5
---

# [PLAN-1346] 动态数组 `[]T` 与内建 `List<T>` 统一

## 0. 变更摘要

联合 M2 已打标，列入 M3-A 首批。先保留旧程序行为，再在普通 Auto 的类型位置开放递归 `[]T`。继续支持 `List<T>`，不更换存储和 ABI。

## 1. 目标

普通单模块、跨文件包能用 `[][]int` 表达不等长的行，能在同一程序混用两种拼写。复验已有 AGE、标准库和生成接口。给 1347 留下借用清单，给 1348 留下长度清单。

## 2. 架构方案

文法在类型位置递归读取空方括号，CST 保留源范围。投影层将每个动态维度构造为现有内建 List 类型引用，经包绑定、类型驻留、实例化进入同一受检程序。表达式、构造器和运行时继续走现有实现。

## 3. 技术栈

Auto 源码、Rust ACE 共享前端、Checked HIR、Typed MIR、AV、AC 与 A2R。Windows x64 MSVC，按 [固定组](../../../scripts/test-groups.toml) 和 [公共语料](../../../crates/auto-lang/test/cases/language.suite.ad) 验证。

## 4. 需求分析与背景调查

承接 [Design 80 §1–4](../../design/80-array-types-and-slices.md) 与 [M3-A 数组类型](../../roadmap-v0.6.md#array-types)。[仓库总览](../../specs/overview.md)说明多目标职责，旧路径按当前检出核实。r2 以联合 `v0.6-M2` 解引用提交 `cae97b7a8f1d86cdab21446c894b642d15ef9828` 为旧行为基线。复核时主线 `0d166580b3` 相对标签仅改 14 份文档。实施从当时 master 建树，先核 `git diff --name-status v0.6-M2 HEAD`，分别记录标签、实施及验收提交。仅授权在 auto-lang 设计立项，实施待确认。外仓只核对公开调用或接收维护者结果，不改外仓。

**开工边界。** 1336、1337 已归档，[签收与标签](../../reviews/1336-windows-joint.md)已核实。无需等待另一轮 Windows 回归才做专树开发。与 1338 共享旧 List 对照，不改变其 P0 判据。开工及合入前分别核对以下并行工作。

- 1350 是受检 Vue/Web 函数绑定。主线 `a1144c678b` 已记录实施完成、待复审，`plan-1350-dev` 冻结在 `7c63e9989d`，涉及同一文法、frontdoor、包绑定、resolve、conformance 注册和 A2X 共享视图，主要改导入与调用。1346 聚焦类型位置。两线先后合入时，后合者同步实际落主版本，核对文法选择顺序、两组用例注册和缓存身份，在 `ace-source` 和 `ace-a2x` 中确认两线的共享入口实际被选中并重跑（含 1350 的 plan1350_web_bindings 与 ts_web_calls）。不得从对方在途树取构建产物。
- 1351 负责 Windows 回归清零与 D-954-2。其 V-05 在主检出单实例执行。避免在该窗口并发重编或跑重组，冻结至回读期间不合入数组实现。若测试选择、工具或源码发生变化，按实际差异重新验证。1351 的回归收据不能替代本计划用例。

[普通包](../../specs/ace-migration/m2-modules.md)已有返回列表拼写。[文法规范](../../specs/auto-syntax/grammar-contract.md)记载部分参数不接收此拼写。[组件回归](../../../crates/av/tests/cases/plan105_list_handlers.rs)依赖 `[]Todo` 追加。[AAC 实例](../../../aac/syntax/syntax_smoke.at) 的 `build_gcand` 含多处嵌套 List。`stdlib/auto/file.at` 的 read_bytes 与 write_bytes 方向不同，需区分现行装配接口、旧声明和实际生成的宿主借用。

## 5. 详细设计

1. 先列单模块、包、AGE、标准库与 API 生成器的输入位置、旧类型身份、写入和调用后是否可读。按拥有数组、参数借用、真实视图、历史未启用、未知分类。真实视图或未知不能直接改义，按 §10 处理。
2. 普通入口覆盖局部、字段、参数、返回及现有支持的泛型实参。`[]List<int>`、`List<[]int>` 与 `[][]int` 同型。覆盖类型参数 T、限定名和已有存储位 str 规则。元素是否合法沿用同位置内建 List 检查。类型名解析不得被同名用户符号截获。按原深度限制给出带位置的错误。

   M2 的 `ret-ty`、`ann-ty` 在 auto-packages 接受部分方括号形态，普通 auto 和 `type-arg` 未普遍开放，`age-model-ty` 也不能作为普通包递归元素的完整语法。按现有 List 类型实参能力递归，长度前缀留给 1348。投影对照 `classify_word_at`、`classify_storage_word` 与 `project_generic_ty` 的参数和存储位规则，检查 `[]str`、`List<str>`、空文本列表及限定名。保留 `aggregates_admission` 的入口隔离。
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
| V-07 | AC-02、AC-03 | 保留 `crates/core/tests/cases/collections_rejects.rs` 的 reject_nested_list 及 source.list-value-context。普通语言以 `15_generics/list-methods.case.ad` 的 325-array-copy-nested 为对照，增加显式 `[][]int` 等价程序。移动内行后复制外层、移除副本行并改值，原值仍为 42。核 AV、AC、A2R 实际结果。 |
| V-08 | AC-03 | [1337 的结果](1337-m2-test-discovery-and-regression-closure.md)已修正 620、630 两个纯整数记录用例。首次移动即拒，AV、AC 为 mir.ownership-required，A2R 为 a2x.ownership-required。另用含 List 字段的资源记录与方括号等价程序验证合法转移、再用拒绝及目标清理，不能拿纯整数反例代替。 |
| V-09 | AC-01、AC-04 | 比对 `stdlib/ace/avc/fs.at`、`stdlib/ace/avrs/file.at` 的 `List<u8>` 参数与返回。沿 1305 原用例复验非 UTF-8、零字节及空输入，在允许的普通类型位置交叉使用 `[]u8` 和 `[]byte`。新增写后再读对照并与原 List 版本核同，返回值按原合同释放。单列 ParamKind 与 Tauri 生成结果，旧映射差异不得被丢弃或暗改。 |

1. `cargo t --list` 核组。定向用 `cargo t ace-source --test-name plan1346`（新增用例注册后），核非零发现。其他组按同法或原入口重放。
2. work 按触面执行完整组 `cargo t ace-syntax ace-source ace-semantics ace-lowering ace-av ace-native ace-a2x`。公共语料运行 `cargo t case-av-language-parity case-ac-language-parity case-a2r-language-parity`，逐格核实选择、实际产物与断言。未接入的新增案例须补注册。先用 `cargo run --offline -p ace-aac-syntax-conformance --bin prepare-native -- D:/autostack/plan-artifacts/plan-1346/aac-native` 制备并将 `AAC1046_NATIVE_DIR` 指向该目录。另跑 `cargo t auto-api-contract ace-abi ace-stdlib ace-aac-syntax` 并用相同种子重放选定 AAC 构建输入，记录工具与模块清单。
3. merge 在冻结提交执行上述适用并集，按实际触面补组。Windows 排除 Linux 与 WSL，交专机。原平台、ignore、资源限制保持。记录发现、运行、条件排除、首败与重放，分列准备、发现、运行、清理与总耗时。零选中和包装器成功不能签收。批量 `cargo t all` 按主检出里程碑和编号规则另判。

## 7. 验收标准

- AC-01 · work 提供、review 复核。旧接口全部有分类和基线，未静默改变借用、写回或 ABI。V-01、V-09。
- AC-02 · work 提供、review 复核。单模块和包各类型位置、嵌套与合法及非法对照通过。V-02、V-03、V-07。
- AC-03 · work 提供、review 复核。跨包同型、缓存一致，三后端值与所有权对照通过。V-04、V-05、V-07、V-08。
- AC-04 · work 提供、review 复核。AGE、AAC 样例和教程验证，输出 1347、1348 的逐项清单。V-01、V-06、V-09。
- AC-05 · merge。冻结提交的 §6 适用组和真实消费者全通过，复审结论、SD 落点、原始失败及解决结果可追溯，路线上只标记已验范围。

## 8. 执行步骤

获准后用 `codex/plan-1346-dev` 和 `C:/Users/zhaop/.codex/worktrees/lang-1346/auto-lang`，按桌面约定关联会话。主检出只做计划簿记。禁止链接，实施和测试在专树。开工登记 `D:/autostack/plan-artifacts/plan-1346/`，按仓规合并时摘要回填、对账清理，移除树前执行 wt-guard。任务跟踪器如可用按原 ID 登记。

- [x] T-01 · work · 前置见 §4 · AC-01、AC-04。核 `grammars/auto-source.at`、`stdlib/auto/file.at`、`crates/auto-api-contract/src/contract.rs`、`crates/core/src/source/age_component.rs` 及实际调用，按 §6.1 建表并重放 V-01、V-06 至 V-09 的 M2 基线，记录 1350、1351 的当前版本和影响。
- [x] T-02 · work · 依赖 T-01 · AC-02。在 `crates/core/tests/cases/` 新增 plan1346 用例并在 `crates/core/tests/conformance.rs` 注册，扩充 `grammars/auto-source.at` 类型分支及 `crates/core/src/source/cst/project.rs` 的 classify_word_at、project_generic_ty，按 §6.1–2 验 V-02、V-03、V-07。
- [x] T-03 · work · 依赖 T-02 · AC-03。核 `crates/core/src/source/packages/binding.rs`、`crates/core/src/source/type_interner.rs` 与 `crates/core/src/source/resolve.rs` 的 intern_list，补混用、跨包重编与所有权 V-04、V-05、V-07、V-08，并复核 `crates/a2x-core/src/semantic_view.rs` 资源分类，执行 §6.2。
- [x] T-04 · work · 依赖 T-03 · AC-01、AC-03。核 `crates/core/src/source/cst/frontdoor.rs`、`crates/core/src/source/age_component.rs`、`crates/a2x-rust/src/lower_coll.rs`。在公共语料注册两种拼写并用 §6.2 复验 V-01 至 V-05、V-07 至 V-09，核 `crates/abi/tests/cases/ffi_1c_owned_str_bytes_1305.rs` 实际选中。
- [x] T-05 · work · 依赖 T-04 · AC-04。用 §6.2 复验 V-06 及 `docs/tour/ch07-collections/01_arrays.at` 可运行示例，更新教程并回填 §9 和两份接口清单。

## 9. 复审记录

2026-12-13 · stage: new | plan_id: PLAN-1346 | plan_revision: 1 | outcome: pass | next: work（待确认及 §4 前置成立）。已核对取号唯一性、YAML、章节、任务与验收引用、固定组定义、文件路径及新增链接。work 回填 §6 命令、提交、用例和结果。review 逐条核 AC、遗漏、兼容、格式、警告和调试残留，记录债务及结论。merge 核 AC-05。各阶段均未执行。

2026-12-13 · stage: new | plan_id: PLAN-1346 | plan_revision: 2 | outcome: pass | next: work（打标前置已满足，待确认开工）。对比 r1 源码基面 `3cd802b52b`、联合标签及 §4 主线。更新并行边界、类型投影、现役字节接口及复制和移动对照。仅核源码、语料和文档结构。未执行实现或测试，无既有执行证据可复用。

2026-12-13 · stage: work-start | plan_id: PLAN-1346 | plan_revision: 2 | outcome: in-progress | next: work。用户目标指令「按顺序完成计划1346，1347和1348」即开工确认。专树 `C:/Users/zhaop/.codex/worktrees/lang-1346/auto-lang`、分支 `codex/plan-1346-dev`，基面 master `657fe5b430`（标签 `v0.6-M2` 解引用 `cae97b7a8f1d`；标签到基面只改文档）。暂存区 `D:/autostack/plan-artifacts/plan-1346/`（owner PLAN-1346，在途）。T-01 分类结论：`[]T` 的全部现有入口均为拥有列表，无真实借用视图，§10 不触发。work 中途 master 前进到 `d9230278ae`（PLAN-1350 合入，触及同一文法/frontdoor/包绑定/A2X 共享视图），已把 master 合入专树（`56cb62dc61`，无冲突），后续证据一律取自合并后修订。

2026-12-13 · stage: work | plan_id: PLAN-1346 | plan_revision: 2 | outcome: evidence | next: 固定组收口后置 execution_done。修订：实现提交 `807df4ff9b`，同步 master（PLAN-1350 合入）`56cb62dc61`，语料 AC 阶段名修正为其后一提交；专树 `C:/Users/zhaop/.codex/worktrees/lang-1346/auto-lang`、分支 `codex/plan-1346-dev`。组内另置 auto-ui 只读检出（`ace-native` 的 `acmod_package_lane.rs` 以相对路径引用 `auto-ui/packages/dock-layout/layout_model.at`），无任何链接。

**实现（等价局部修正）**。文法只在规则段末尾新增 `dyn-arr-ty(profiles: [auto, auto-packages])`：`[` `]`（同行）+ 同行完整 `ann-ty` 元素，并在 `ret-ty`/`ann-ty`/`type-arg`/`optional-inner` 四处加一条先行臂。投影层 `classify_word_at` 的既有 `list` 分支按结构投为 `List<elem>`，`intern_list` 按元素类型去重，因此类型身份、实例表、签名和三后端降层都不需要改动——`crates/core/src/source/cst/project.rs`、`packages/binding.rs`、`type_interner.rs`、`resolve.rs`、`semantic_view.rs` 均只核未改。与原步骤的差异：核心用例放 `crates/core/tests/cases/plan1346_dynamic_array_type.rs`（13 例，编译期身份与拒绝）；运行期、跨包与所有权放 `crates/av/tests/cases/plan1346_dynamic_array_runtime.rs`（11 例，AV 实跑 + arena 账本 + `compile_package_product_auto` 包闭包 + AGE 组件场景）；A2R 孪生放 `crates/a2x-worker/tests/cases/plan1346_dynamic_array_a2r.rs`（6 例，真实 rustc）。core crate 无法运行 AV 与完整包链，故 V-04/V-05/V-08 的运行期证据由后两者提供。公共语料新增 `crates/auto-lang/test/cases/language/07_collections/array-type-syntax.case.ad`（11 例，AV/AC/A2R 同源）并登记进 `language.suite.ad`。

**文法身份**。对 master 逐 profile 比较编译产物：`core/age-component/age-package/record/closures/scheduler/config-document/numeric/aggregates/packages-aggregates-ct/packages-modules` 字节相同；仅 `auto`（263→264 条规则）、`auto-packages`（265→266）、`aac`（483→484）按预期变化。冻结 grammar-id 测试（`plan981_grammar_scope` 等）全部通过，无需重基线。`[N]T` 不走新规则：auto-packages 面仍落 `age-list-ty` 旧臂，普通 auto 面保持原拒绝。

**T-01 分类表（AC-01，全部为拥有列表，无真实视图）**。`stdlib/auto/file.at:30,35` `read_bytes` 返回拥有、`write_bytes` 参数只读无写回；`stdlib/ace/avrs/file.at:34-35` 与 `avc/fs.at:26-27` `List<u8>` 参数调用期借用（宿主 `&[u8]`/`const ace_byte_t*`）、返回拥有；`age_component.rs:9040 field_ann`、`:11284 root_list_ann` 把 `[]T`/`[N]T` 投为 List 并丢长度，`:8693` 与 `frontdoor.rs:1870` 只给 `[]T` 发具名访问器、`[N]T` 不发；`auto-api-contract/src/contract.rs:189-196` 两种方括号都归 `ParamKind::Array`（无拥有/借用轴），`targets/tauri.rs:52-69` 都发射 `Vec`；`aac/syntax/syntax_smoke.at:467 build_gcand` 用 `List<List<int>>`（无方括号拼写）。唯一真实的写回是 `stdlib/ace/sys/{buffer,fsx,file}.at` 的 `out List<int>` 追加参数，属普通 Auto 语义，与方括号拼写无关。结论：§10 不触发。

**实测对照**。`[]List<int>`、`List<[]int>`、`[][]int`、`List<List<int>>` 的 HIR 类型表与全 `List` 程序逐行相同（仅一个 `t_list_i32` 与一个 `t_list_list_i32`）；同名用户类型 `List` 不截获；`fn f(x []int)` 遇 `[]bool`/`List<bool>` 在 Verify 报 `source.type-mismatch`，跨包同理。V-07 方括号版 `325-array-copy-nested` 三端均为 42。V-08 含列表字段的记录：合法移动三端通过且 AV arena 分配=释放、live=0；移动后再读 AV/AC 为 `mir.use-after-move`（不是纯整数 620/630 的 `mir.ownership-required`）。V-09 `[]u8` 与 `[]byte` 同元素类型（0、255、128、空表），`ffi_1c_owned_str_bytes_1305` 三例在 ace-abi 中实际选中并通过。V-06 按 `build_gcand` 参数形状做小型孪生（四个二维列表参数跨拼写 + 两个 int），值 27、分配数相同；AAC 主体未换写。

**给 1347 的借用清单**。逐项结论：不得改为视图——(1) `stdlib/auto/file.at` read_bytes/write_bytes；(2) avrs/avc 的 `List<u8>` 字节接口；(3) AGE `[]Todo` 状态与 `frontdoor.rs:1870` 的 `[]T` 具名访问器（返回列表本身）；(4) `stdlib/ace/sys/{buffer,fsx,file}.at` 的 `out List<int>` 写回参数；(5) API 生成器 `ParamKind::Array`/Tauri `Vec`。可评估但不能静默切换——`write_bytes` 类只读参数（需新签名）。名称核查：`Slice` 类型名未被占用；`.slice(a, b)` 目前只在文本接收者上（`resolve.rs:203 BuiltinMethod::Slice`，结果为借用 `str`），列表无 `slice` 臂。

**给 1348 的长度清单**。读长度或丢长度的位置：(1) `grammars/auto-source.at` `age-list-ty` 的 `len`（age-component/age-package/auto-packages 三面可读）；(2) `cst/project.rs classify_word_at` 的 list 分支只取元素；(3) `age_component.rs:9040 field_ann`、`:11284 root_list_ann` 取首个 `]` 之后的元素，`:8693` 与 `frontdoor.rs:1876` 以 `[` 且非 `[]` 作为「不发访问器」的判据；(4) `auto-api-contract/src/contract.rs:192-196` `[N]T`→`Array`、`targets/tauri.rs:58-69` →`Vec`；(5) `a2x-rust/web_lib.rs:563` 与 `auto-generation-core` 把 `[]T` 归一为 `List<T>`；(6) 既有实例 `plan1216_wave5b.rs` CalendarStore 的 `[12]int`。普通 auto 面当前对 `[3]int`/`[0]int` 的首诊断为 `source.unsupported`（语料用例 100 已冻结三端）。

**偏离与说明**。(a) 向嵌套列表追加列表字面量需 `.move`（`rows.push([1, 2].move)`），`rows.push([1, 2])` 在旧 `List<List<int>>` 拼写下同样报 `source.move-required`，`[]T` 沿用，见 D-1346-02。(b) 教程 `docs/tour/ch07-collections/01_arrays.at` 原有写法（`fn main()`、`print(x)`、`buffer.len`）不是受检 Auto 面的可运行程序，仓内也无执行它的测试；本计划只更正其「`[]T` 是视图」的错误陈述并加入经 AV 用例验证的类型写法，未把它改写成可运行文件。(c) 并行边界：1350 已于 work 期间合入，合并后 `ace-source`（含 `plan1350_web_bindings`）与 `ace-a2x`（含 `ts_web_calls`）均实际执行并通过；1351 的 V-05 窗口未见触发，合入前再核。

**债务候选**（复审后入 KNOWN-DEBT）。D-1346-01 类型嵌套无显式深度上限：`[]` 与 `List<` 两种拼写在约 3072 至 4096 层间栈溢出（1024 层正常），既有行为。D-1346-02 嵌套列表字面量追加需 `.move`，既有行为。D-1346-03 A2R 把嵌套列表的借入行传给列表形参时生成 `&mut &A2xList<i32>`，rustc 拒绝；两种拼写生成代码逐字节相同（`plan1346_a2r_borrowed_row_to_list_parameter_twin_agrees`）。D-1346-04 A2R 不拒绝「含列表字段的记录移动后再读」，输出 `value:4`，AV/AC 为 `mir.use-after-move`；孪生同（`plan1346_a2r_moved_record_with_list_field_twin_agrees`）。D-1346-05 Tauri 生成器把 `byte` 映为 `i8` 而 `contract.rs` 归 Int（Design 80 已记），本计划未动。

2026-12-13 · stage: work | plan_id: PLAN-1346 | plan_revision: 2 | outcome: landed-pending-gates | next: 1347、1348 后统一全量验证，再做独立复审、归档。**用户裁定（2026-12-13）**：先继续做完 1347 与 1348，再统一全面测试；1346 代码先行落 master 并清理专树。**落主**：master 第二次前进（`e046d32044`，含 `#[readonly]` 字段、`Deque<T>`、`List.same_ref`）后再次合入专树（`96886bc2b3`，无冲突），快进落主即该提交。落主前冒烟：文法相对最新 master 仍只有 `auto`/`auto-packages`/`aac` 三面变化；`plan1346` core 13 例、`plan981_grammar*` 5 例与 syntax 各 crate 全绿。**清理**：`wt-guard` 两树均 clean 后移除 `lang-1346/{auto-lang,auto-ui}`、分支 `codex/plan-1346-dev` 与组目录；暂存区仅留 `logs/`（运行产物与 AAC native 已删）。**未闭合门（T-04 保持未勾，AC-05 未成立）**，合并前修订 `1e04448947` 上的固定组结果：通过——A2R 语料 555、ace-syntax 175、ace-source 1384、ace-semantics 301、ace-lowering 12、ace-a2x 690、auto-api-contract 24、ace-stdlib 2、ace-native 530（重跑）、AC 语料 541（重跑，修正阶段名后）。未闭合——(1) ace-av 两次都被普通组 1800 秒截止杀掉（首轮 384、次轮 460 个未执行），已执行部分 2118/2037 通过，失败项均为加密/摘要/压缩/进程/文件遍历等外部集成用例的墙钟超时，无类型或文法相关失败；(2) AV 语料视图 637 通过、0 功能失败，`py.slicing.1127.numpy-torch` 与 `py.float-args.1129.torch-lr-computed` 两行报 `av.resource.execution-wall`（torch 外部调用墙钟预算），`py.slicing/1090` 类 infra 行需隔离重放；(3) ace-abi 首轮 444/453，9 个失败为 10 秒门超时与缺少 `ace_std_sqlite.dll`（已补建），重跑被中断未见终态；ace-aac-syntax 首轮因 AAC native 驱动先于合并制备而身份不符，重跑被中断未见终态。机器当时有其他会话 40+ 个编译进程。以上统一验证阶段在空闲时重跑并补记。独立复审未做，计划保持 `executing`，不归档。


- T-04 补记：公共语料已登记 `07_collections/array-type-syntax.case.ad`（`av.parity.1346.*` 六格）；`ffi_1c_owned_str_bytes_1305` 的实际选中未单独核对，不据此宣称已验。
- 1348 之后 `[N]T` 的合同已改为定长数组（Design 82），本计划「长度被丢弃」的旧表述以 1348 为准。
2026-12-15 · stage: review | plan_id: PLAN-1346 | commit: master `97e543392e` | outcome: archived | next: 无。
- **用户裁定（2026-12-15）**：另一会话已在 master 完成综合测试通过（提交 `97e543392e`，ACE 零失败回执 `90f1787afd`），PLAN-1346 归档并清理。独立复审按此裁定以收口核对的形式完成，未另行全量重跑。
- 收口核对（master `97e543392e`）：`ace-core --test conformance` 的 plan1346/1347/1348 定向 40 例、`ace-av --test conformance` 的 plan1346/1347/1356 定向 27 例、`ace-core --lib` 185 例全部通过。
- 遗留以具名债务保留，不因归档关闭：D-1346-01 至 D-1346-05（本次登记）。
- 清理：计划文件移入 `docs/plans/archive/`；专树组与 `plan-artifacts/plan-{n}` 此前已删除，本次无残留。全量回归按用户裁定由测试流水线在主检出执行，不在本计划内重跑。

## 10. 待澄清事项

若 V-01 或 V-09 发现现行 `[]T` 确为视图或存在未分类调用，work 给出最小复现及受影响接口。语言维护者先确认保留旧行为的迁移顺序，必要时调整 1347 前置并修订两计划。受影响入口在此之前不得切换，AC-01 不关闭。
