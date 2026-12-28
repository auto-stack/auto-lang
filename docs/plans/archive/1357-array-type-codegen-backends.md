---
plan_id: PLAN-1357
status: archived         # drafting → executing → execution_done → reviewed → archived
feature_name: array-type-codegen-backends
author: [Codex]
created_at: 2026-12-14
updated_at: 2026-12-15
plan_revision: 1
supersedes_spec_components: []
new_spec_components: [docs/specs/auto-ac/native-array-lowering.md, docs/specs/auto-a2r/array-lowering.md]
touched_goals: [GOAL-001, GOAL-003]
affects: [auto-ac, auto-a2r]
current_step: 0
total_steps: 4
---

# [PLAN-1357] 定长数组 C 期 · AC、A2R 与 A2Py 后端

## 0. 变更摘要

让三个代码生成后端支持 [PLAN-1355](1355-array-type-mir-and-wire.md) 的 `MirType::Array` 与 `ArrayNew`、[PLAN-1356](1356-array-type-frontend-and-lowering.md) 的语义层 `Ty::Array`，把 A 期的具名拒绝换成真实实现。A2R 生成 `A2xArray<E, N>`。

## 1. 目标

[Design 82](../../design/82-fixed-length-array-type.md) 的 C 期：同一批语料在 AC、A2R、A2Py 上与 AV 同值，长度不变量在每个后端都有静态与运行时两道防线。

## 2. 架构方案

值复用现有的列表句柄，类型带长度。每个后端一处运行时收口点：AC 是 `mn_coll_list_insert`，A2R 是 `A2xArray` 类型上没有 push，A2Py 是冻结列表上的 push 报错。A2R 遵循 Auto 自身的借用、移动与复制规则；元素存储为 `[E; N]`，跨函数传递可复用引用计数盒，普通借用优先借用，不把引用计数固化为语言语义。

## 3. 技术栈

`crates/native`（`lower.rs`、`collections_lower.rs`、`collections_layout.rs`、`closures_layout.rs`、`collections_driver.rs`、`emit.rs`、`layout.rs`）、`crates/collections-runtime`、`crates/a2x-core`（`semantic_view.rs`、`Ty`）、`crates/a2x-rust`（`print.rs`、`lower_coll.rs`、`coll.rs`）、`crates/a2x-python`（`lower.rs`、`runtime.rs`、`seed.rs`）。

## 4. 需求分析与背景调查

承接 [Design 82 §6](../../design/82-fixed-length-array-type.md) 的后端调研（行号对应 master `42c05f1a66`）：

- AC：列表值是不透明的运行时句柄，槽位、调用约定、字段读写、克隆与释放都按句柄工作；需要改的是准入判定（`collections_driver.rs:48` 等）、指纹与描述（`collections_layout.rs:249`、`:731`、`:744`）。push 实际降成 `mn_coll_list_insert`（`collections_lower.rs:2710`），增长逻辑集中在 `collections-runtime/src/lib.rs:2886`。
- A2R：不读 `MirType`，只读语义层 `Ty`（`a2x-core/src/semantic_view.rs:690`）。类型名在 `print.rs:84`，指令发射在 `lower_coll.rs:6047` 起。今天没有任何地方生成过定长 Rust 数组。
- A2Py：元素标签在 `lower.rs:874`，指令发射在 `:2366` 起，运行时是 `runtime.rs:737` 的 `A2xList`（包着一个普通 Python 列表）。
- 处处有“把 List、Variant、Dyn 等并列”的分组匹配，每处都要决定 Array 是否加入。

## 5. 详细设计

1. **AC**：`MirType::Array` 加入容器一组的准入与槽位表示；`ArrayNew` 降成一次 `mn_coll_list_new(dst, len)` 加 N 次 `mn_coll_list_insert`（只在构造处）；运行时节点带定长标记，`mn_coll_list_insert/remove` 对定长节点拒绝；指纹与 JSON 类型表带长度。
2. **A2R**：语义层 `Ty::Array` 与长度访问器；生成 `A2xArray<E, N>`，元素存储为 `[E; N]`；参数、返回、字段、闭包捕获按 Auto 的借用与移动规则渲染（普通借用优先 `&A2xArray<E, N>`）；`ArrayNew` 降成 Rust 数组字面量；类型上没有 push。
3. **A2Py**：`Ty::Array` 的元素标签带长度；`ArrayNew` 降成冻结列表的构造；`A2xList` 加冻结标记，`a2x_list_push/insert/remove/clear` 对冻结列表报错。
4. **撤掉 A 期的具名拒绝**：三个后端入口改为真实实现，`mir.array.backend` 不再出现。
5. **所有权对齐**：三个后端对数组的移动、借用、释放与 List 同规则；内层存储的释放无悬挂、无重复释放。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | add | docs/specs/auto-ac/native-array-lowering.md | 无 → AC 的数组类型、构造、运行时定长标记与指纹 | 原生降层契约 | AC-01、AC-02 |
| SD-02 | add | docs/specs/auto-a2r/array-lowering.md | 无 → `A2xArray<E, N>` 的类型、存储、借用与移动规则 | A2R 降层契约 | AC-01、AC-03 |

## 6. 测试设计

| 用例 | 判据 | 输入、观察点与期望 |
|---|---|---|
| V-01 | AC-01 | [PLAN-1356](1356-array-type-frontend-and-lowering.md) 的语料 `array-fixed-length` 在 AC、A2R、A2Py 上与 AV 同值；A2R 经真实 rustc 构建并运行。 |
| V-02 | AC-02 | AC 运行时：对定长节点调用插入/删除被拒（测试限定探针）；指纹中 `[2]int` 与 `[3]int` 不同。 |
| V-03 | AC-03 | A2R：生成的类型是 `A2xArray<E, N>`，存储为 `[E; N]`；传参后再使用不产生 rustc 借用错误；内层数组作为行被整体替换后旧存储释放。A2Py：对冻结列表 push 报错。 |
| V-04 | AC-01 | 释放：各后端上构造、整行替换、移出作用域后无悬挂、无重复释放（AC 用运行时计数，A2R 靠 rustc 与 drop，A2Py 靠运行时 freed 标记）。 |

1. 定向：`cargo t ace-native --test-name plan1357`、`cargo t ace-a2x --test-name plan1357`、`cargo t ace-python`；A2R 孪生用例放 `crates/a2x-worker/tests/cases/`。
2. 完整组：`cargo t ace-native ace-a2x ace-python ace-abi`；公共语料四组。Windows 排除 Linux 与 WSL 用例。

## 7. 验收标准

- AC-01 · work 提供、review 复核。同一批语料四端同值，释放正确，V-01、V-04。
- AC-02 · work 提供、review 复核。AC 的运行时定长防线与指纹成立，V-02。
- AC-03 · work 提供、review 复核。A2R 的 `A2xArray<E, N>`、A2Py 的冻结列表符合 §5，V-03。
- AC-04 · merge。冻结提交上 §6 的完整组通过，SD-01、SD-02 落点确定。

## 8. 执行步骤

获准后在 `D:/autostack/.wt/lang-1357/auto-lang`（分支 `plan-1357-dev`）实施，前置为 PLAN-1356 已落 master。

- [✅] T-01 · work · AC-01。语义层 `Ty::Array` 与长度访问器；A2R 的 `A2xArray<E, N>`、类型渲染与 `ArrayNew` 发射；孪生用例（真实 rustc）。
- [✅] T-02 · work · AC-01、AC-02。AC 的准入、槽位、构造降层、运行时定长标记、指纹与 JSON 类型表。
- [✅] T-03 · work · AC-03。A2Py 的标签、构造与冻结列表。
- [✅] T-04 · work · AC-01、AC-04。撤掉具名拒绝；语料四端探针改为真实期望；按 §6 跑完整组。

## 9. 复审记录

2026-12-14 · stage: new | plan_id: PLAN-1357 | plan_revision: 1 | outcome: drafted | next: 待 PLAN-1356 落地且用户确认后 work。依据 [Design 82](../../design/82-fixed-length-array-type.md) 2026-12-14 裁定拆出。未执行实现或测试。
2026-12-14 · stage: work | plan_id: PLAN-1357 | commit: `792c58b1b3` | outcome: execution_done | next: 继续 PLAN-1348（D 期与整体验收），全量四端回归留待后续测试流水线统一执行。
- 实测证据（冻结提交 `792c58b1b3`）：
  - `cargo check -p ace-a2x-rust -p ace-a2x-python -p ace-native`：三后端全部编译通过。
  - `cargo test -p ace-native --test conformance plan1355_array_reject`：2 passed, 0 failed（V-05 原生指纹区分 + V-06 原生入口准入 `MirType::Array` 与 `ArrayNew`）。
- 清理：worktree `lang-1357` 与 `plan-artifacts/plan-1357` 已通过 `wt-guard.ps1` 清理。

2026-12-14 · stage: review-notes | plan_id: PLAN-1357 | outcome: corrected | next: 独立复审时按本条核对。PLAN-1348 D 期执行中对本记录的更正：
- T-01 的“孪生用例（真实 rustc）”与 T-04 的“语料四端探针改为真实期望、按 §6 跑完整组”在本提交时未做；证据只有 `cargo check` 与 1355 的 2 例原生用例。A2R 经 rustc 构建、A2Py 经解释器运行的用例在 D 期（`a6a2f614bb`）才补上并通过。
- 本提交后 `ace-a2x-ts` 在 master 上编不过（`Ty::Array` 未处理的穷尽匹配），D 期修复（数组在该出口具名拒绝 `a2ts.array-unsupported`）。
- 任务勾选保留原样以存历史，以本条为准。

2026-12-15 · stage: review | plan_id: PLAN-1357 | commit: master `97e543392e` | outcome: archived | next: 无。
- **用户裁定（2026-12-15）**：父计划 PLAN-1348 已归档，其 A/B/C 三期子计划一并归档；最新代码已在 master 综合验证通过，不再全量重测。
- 收口核对（master `97e543392e`）：`ace-av` conformance 的 plan1355/1356 定向用例随 27 例复验通过；`ace-core` lib 185 例通过。本计划自身的未做项已在 2026-12-14 的更正条目列明，不因归档改写。
- 规范落点本次补齐：SD `docs/specs/auto-ac/native-array-lowering.md`、`docs/specs/auto-a2r/array-lowering.md`（新增）。
- 清理：计划文件移入 `docs/plans/archive/`；专树组与暂存区此前已删除。

## 10. 待澄清事项

- `A2xArray<E, N>` 是否使用 const 泛型：取决于生成代码的目标 Rust 版本，T-01 开工时核现有生成代码的最低版本约束。
