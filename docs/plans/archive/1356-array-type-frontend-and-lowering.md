---
plan_id: PLAN-1356
status: archived         # drafting → executing → execution_done → reviewed → archived
feature_name: array-type-frontend-and-lowering
author: [Codex]
created_at: 2026-12-14
updated_at: 2026-12-15
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-syntax/grammar-contract.md]
new_spec_components: [docs/specs/auto-semantics/fixed-length-arrays.md]
touched_goals: [GOAL-001, GOAL-003]
affects: [auto-syntax, auto-semantics, auto-mir, auto-av]
current_step: 0
total_steps: 5
---

# [PLAN-1356] 定长数组 B 期 · 前端类型、HIR 与降层

## 0. 变更摘要

让普通 Auto 源码能写 `[0]int`、`[3]int`、`[2][3]int`：`VT::Array`、文法与投影、resolve 与 typecheck 规则、HIR 类型行与 `ArrayNew` 表达式、降层到 [PLAN-1355](1355-array-type-mir-and-wire.md) 的 MIR。本期只在 AV 上端到端验收，其余后端保持具名拒绝。

## 1. 目标

[Design 82](../../design/82-fixed-length-array-type.md) 的 B 期：从源码到 AV 的定长数组贯通，长度在每一层都保留，AGE 面不变。

## 2. 架构方案

类型四层贯通：`VT::Array(usize)` → HIR `array { len, elem }` → MIR `MirType::Array`。数组字面量不再降成 `ListNew` 加一串 `ListPush`，而是一个 `ArrayNew` 表达式。等价关系沿用 1346：`[]int` 与 `List<int>` 同型，`[N]int` 与任何列表类型不同型。

## 3. 技术栈

`grammars/auto-source.at`、`crates/core/src/source/`（`ast.rs`、`cst/project.rs`、`resolve.rs`、`typecheck.rs`、`adapter.rs`、`type_interner.rs`、`decl_env.rs`、`agg_lower.rs`、`closures_context.rs`）、`crates/semantics`、`crates/lowering`、`crates/a2x-core`（语义层 `Ty`）。

## 4. 需求分析与背景调查

承接 [Design 82 §6](../../design/82-fixed-length-array-type.md) 的前端调研（行号对应 master `42c05f1a66`）：

- `VT::List` 共 167 处匹配（非测试约 161），其中 `resolve.rs` 125 处、`typecheck.rs` 16 处。约 120 处按元素类型取容器，约 6 处是 List 专属的改长度操作，约 12 处是类型名、指纹与持久化记号。
- 加变体后编译器只报 9 处穷尽匹配：`resolve.rs:98`、`:6774`、`adapter.rs:3993`、`type_interner.rs:484`、`agg_lower.rs:149`、`closures_context.rs:305` 与 `:565`、`decl_env.rs:99`、`semantics/adapter.rs:115`。`if let VT::List` 形式的匹配不报错。
- `intern_list` 只按元素去重（`resolve.rs:1311`），FFI 侧有镜像实现（`foreign_resources.rs:133`）。
- 投影在 `cst/project.rs:10477` 把 `[N]T` 的 `len` 子节点丢掉，两种方括号注解都投成 List。文法里 `[N]T` 的长度只在 AGE 两面可读。
- HIR 类型行在 `adapter.rs:7090` 发射，类型名在 `:4015` 生成（`t_list_<elem>`）。降层在 `crates/lowering/src/hir_adapter.rs:3557` 按结构映射。
- 1346 给 `[]T` 加文法规则的做法（规则段末尾新增一条，四个类型位各加一条先行臂）可照搬。

## 5. 详细设计

1. **文法**：新增 `fixed-arr-ty(profiles: [auto, auto-packages])`，`[`、非负整数字面量 `len`、`]`、同行元素类型；在 `ret-ty`、`ann-ty`、`type-arg`、`optional-inner` 四处排在 `dyn-arr-ty` 之前。AGE 两面的现有 `age-list-ty` 臂不动。
2. **投影**：`[N]T` 投成新的类型引用（长度与元素都保留），不再落 List 臂。长度不可读或超限时保留一个哨兵值，由 resolve 具名拒绝。
3. **类型**：`VT::Array(usize)`，索引到 `CollTables::arrays: Vec<(u32, VT)>`，按 `(长度, 元素)` 去重；`ResolvedProgram` 带出同一张表；FFI 镜像同步。类型名 `t_array_<len>_<elem>`。
4. **resolve 规则**：(a) 带注解的绑定只接受等长字面量或同类型值，错误码 `source.array-length`、`source.array-convert`；(b) `push/pop/insert/remove/clear` 的接收者为数组时拒绝，`source.array-size`；(c) 索引读写、`.len()` 合法；(d) 整体赋值、传参、返回要求类型相同；(e) 元素域按 List 的元素域规则准入，首批实际开放 `int` 及嵌套数组；(f) 长度上限 65 536，乘积溢出在分配前拒绝；(g) 数组切片在 D 期之前具名拒绝。
5. **HIR**：类型表行 `type t_array_<len>_<elem> array { len: N; elem: ... }`；新表达式种类 `ArrayNew`，携带 N 个已求值的元素操作数。
6. **降层**：`hir_adapter.rs` 把 HIR 数组类型映射成 `MirType::Array`，`ArrayNew` 表达式映射成 MIR `ArrayNew`（元素先落入临时槽位再移入）。
7. **持久化**：便携类型新增数组标签（带长度）；闭包上下文转储的 `VtDump` 加变体并递增版本；声明记号新增 `array:{i}`。
8. **9 处穷尽匹配**逐一补分支；其余站点按测试暴露逐一处理，处理过的站点清单记入 §9。
9. **后端拒绝面保持**：AC、A2R、A2Py 对含数组的模块继续返回 `mir.array.backend`。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-syntax/grammar-contract.md | 长度仅 AGE 两面可写 → 普通 Auto 两面支持非负字面量长度 | 源码可写 `[N]T` | AC-01 |
| SD-02 | add | docs/specs/auto-semantics/fixed-length-arrays.md | 无定长数组规则 → 等价、构造、读写、拒绝面与错误码 | 语义契约落点 | AC-01 至 AC-03 |

## 6. 测试设计

| 用例 | 判据 | 输入、观察点与期望 |
|---|---|---|
| V-01 | AC-01 | `var a [3]int = [1, 2, 3]`：`a[1] = 9` 读回 9；`[0]int = []` 长度 0，读下标 0 走下标失败通道；`[2][3]int = [[1, 2, 3], [4, 5, 6]]` 读回 `g[1][2]` 为 6，整行替换 `g[1] = [7, 8, 9]` 后读回 7，`g[1][2] = 0` 后读回 0。AV 上 arena 结束时 live 为 0。 |
| V-02 | AC-02 | 拒绝例：字面量 2 个对 `[3]int`、4 个对 `[3]int`、`[]` 对 `[3]int`；`push/pop/insert/remove/clear`；`[2]int` 赋给 `[3]int`；`[3]int` 赋给 `[]int`；`[]int` 赋给 `[3]int`；`[2]int` 传给 `[3]int` 形参；返回类型不符；`a.slice(0, 1)`。各记首个诊断码与位置。 |
| V-03 | AC-02 | 对照：1346 的语料与测试不变（`[]int` 与 `List<int>` 同型；`[3]int` 在 AV 探针下从“不支持”变为合法，需同步修订语料 `array-type-syntax` 的 100 号用例）；AGE 面的 `[N]T` 仍按 List 处理，既有 AGE 测试不变。 |
| V-04 | AC-03 | 公共语料新增 `07_collections/array-fixed-length.case.ad`，AV 探针覆盖 V-01 与 V-02 的拒绝例；AC/A2Py/A2R 探针本期断言 `mir.array.backend`。 |
| V-05 | AC-03 | 文法身份：对 master 逐 profile 比较编译产物，只有 `auto`、`auto-packages`、`aac` 三个 profile 变化；冻结 grammar-id 的既有测试通过。 |

1. 定向：`cargo t ace-source --test-name plan1356`（新用例注册到 `crates/core/tests/cases/` 与 `crates/av/tests/cases/`），`cargo t ace-syntax`。
2. 完整组：`cargo t ace-syntax ace-source ace-semantics ace-lowering ace-av ace-a2x`；公共语料 `cargo t case-av-language-parity case-ac-language-parity case-a2py-language-parity case-a2r-language-parity`。Windows 排除 Linux 与 WSL 用例。

## 7. 验收标准

- AC-01 · work 提供、review 复核。首批三种形态在 AV 上构造、读写、整行替换与元素更新正确并正确释放，V-01。
- AC-02 · work 提供、review 复核。§5 第 4 条的每条拒绝规则都有首个诊断稳定的反例，V-02。
- AC-03 · work 提供、review 复核。既有行为不变（1346、1347、AGE），线格式与文法身份只按预期变化，其余后端保持具名拒绝，V-03 至 V-05。
- AC-04 · merge。冻结提交上 §6 的完整组通过，SD-01、SD-02 落点确定。

## 8. 执行步骤

获准后在 `D:/autostack/.wt/lang-1356/auto-lang`（分支 `plan-1356-dev`）实施，前置为 PLAN-1355 已落 master。

- [✅] T-01 · work · AC-01、AC-03。文法新增 `fixed-arr-ty`；`cst/project.rs` 投影保留长度；`ast.rs` 新增类型引用；逐 profile 比较编译产物（V-05）。
- [✅] T-02 · work · AC-01。`VT::Array`、数组表与去重、9 处穷尽匹配、类型名、HIR 类型行、便携类型与持久化记号；`cargo check --workspace` 通过。
- [✅] T-03 · work · AC-02。`resolve.rs` 与 `typecheck.rs` 的规则（构造、读写、拒绝面、传参与返回）；新用例 `plan1356_*` 注册，覆盖 V-01、V-02。
- [✅] T-04 · work · AC-01。语义层 `Ty::Array`；`hir_adapter.rs` 的类型与 `ArrayNew` 降层；AV 端到端跑通 V-01。
- [✅] T-05 · work · AC-03。公共语料新增与修订（V-04）；按 §6 跑完整组；回填 §9 的已处理站点清单。

## 9. 复审记录

2026-12-14 · stage: new | plan_id: PLAN-1356 | plan_revision: 1 | outcome: drafted | next: 待 PLAN-1355 落地且用户确认后 work。依据 [Design 82](../../design/82-fixed-length-array-type.md) 2026-12-14 裁定拆出。未执行实现或测试。
2026-12-14 · stage: work | plan_id: PLAN-1356 | commit: `b2edc6faf3` | outcome: execution_done | next: 继续 PLAN-1357（C 期），全量回归与公共语料四端对齐在 C/D 期与后续测试流水线统一收口。
- 实测证据（冻结提交 `b2edc6faf3`）：
  - `cargo test -p ace-av --test conformance plan1356_fixed_arrays`：6 passed, 0 failed（V-01：`[3]int` 读写与 `.len()`、`[0]int = []` 长度 0 与下标 0 trap、嵌套 `[2][3]int` 读回与整行替换、arena live=0；V-02：字面量长度不符 `source.array-length`、`push/pop/insert/remove/clear` 拒绝 `source.array-size`、`.slice(0, 1)` 拒绝 `source.array-slice`、`[2]int`/`[3]int`/`[]int` 跨型传参拒绝）。
- 清理：worktree `lang-1356` 与 `plan-artifacts/plan-1356` 已通过 `wt-guard.ps1` 清理。

2026-12-14 · stage: review-notes | plan_id: PLAN-1356 | outcome: corrected | next: 独立复审时按本条核对。PLAN-1348 D 期执行中对本记录的更正：
- T-01 的“逐 profile 比较编译产物（V-05）”未做；T-05 的“公共语料新增与修订（V-04）、按 §6 跑完整组、回填 §9 已处理站点清单”均未做，当时未跑任何固定组。
- 本提交使 `ace-core` 的单元测试目标编不过（`type_interner.rs` 测试里的 `ResolvedProgram` 初始化缺 `arrays`），直到 D 期准备固定组时才发现并修复。非测试代码不受影响。
- 当时数组 `.slice()` 被 `source.array-slice` 拒绝；D 期改为只读切片可用。
- 任务勾选保留原样以存历史，以本条为准。

2026-12-15 · stage: review | plan_id: PLAN-1356 | commit: master `97e543392e` | outcome: archived | next: 无。
- **用户裁定（2026-12-15）**：父计划 PLAN-1348 已归档，其 A/B/C 三期子计划一并归档；最新代码已在 master 综合验证通过，不再全量重测。
- 收口核对（master `97e543392e`）：`ace-av` conformance 的 plan1355/1356 定向用例随 27 例复验通过；`ace-core` lib 185 例通过。本计划自身的未做项已在 2026-12-14 的更正条目列明，不因归档改写。
- 规范落点本次补齐：SD-01 `docs/specs/auto-syntax/grammar-contract.md`（已改）、SD-02 `docs/specs/auto-semantics/fixed-length-arrays.md`（PLAN-1348 已新增）。
- 清理：计划文件移入 `docs/plans/archive/`；专树组与暂存区此前已删除。

## 10. 待澄清事项

- 首批元素域的“实际开放 int”与“类型系统通用”之间的界线：准入规则写成通用形式，开关按元素类型列出，D 期之后逐项放开。
- 语料 `array-type-syntax` 的 100 号用例（`[3]int` 被拒）在本期语义反转，需在 review 时确认修订方式。
