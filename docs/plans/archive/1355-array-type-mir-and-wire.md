---
plan_id: PLAN-1355
status: archived          # drafting → executing → execution_done → reviewed → archived
feature_name: array-type-mir-and-wire
author: [Codex]
created_at: 2026-12-14
updated_at: 2026-12-15
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-mir/collection-place-profile.md]
new_spec_components: [docs/specs/auto-mir/array-type-and-array-new.md]
touched_goals: [GOAL-001, GOAL-003]
affects: [auto-mir, auto-av, auto-ac]
current_step: 1
total_steps: 5
---

# [PLAN-1355] 定长数组 A 期 · MIR 类型、`ArrayNew` 与线格式

## 0. 变更摘要

在 Typed MIR 增加独立的 `MirType::Array { len, elem }` 与构造指令 `ArrayNew`，接入 ABC 线格式、`mir_verify`、所有权格与 AV 执行，并把长度写进所有指纹。本期之后源码还写不了 `[N]T`，AC/A2R/A2Py 对含数组的模块具名拒绝。

## 1. 目标

[Design 82](../../design/82-fixed-length-array-type.md) 的 A 期：把“长度参与类型身份、构造时恰好 N 个元素、所有可达路径不能改变长度”在 MIR 层证明并落地，为 B/C/D 期提供稳定的底座。

## 2. 架构方案

类型独立、值复用。`MirType::Array` 与 `MirType::List` 并列，派生 `PartialEq` 即等价规则（含长度）。值仍是现有的列表缓冲区句柄，`ListBuf` 加定长标记。长度不变量由 `mir_verify` 的四条规则保证（Design 82 §3.4），运行时定长标记是纵深防御。

## 3. 技术栈

Rust，`crates/av-core`（`mir.rs`、`abc.rs`、`mir_verify/`、`ownership.rs`、`av.rs`、`layout.rs`、`contract.rs`、`program_snapshot.rs`）、`crates/native`（指纹、后端拒绝）、`crates/a2x-core`、`crates/a2x-python`（后端拒绝）。Windows x64 MSVC。

## 4. 需求分析与背景调查

承接 [Design 80 §3.3](../../design/80-array-types-and-slices.md) 与 [Design 82](../../design/82-fixed-length-array-type.md)（2026-12-14 用户裁定）。现状（行号对应 master `42c05f1a66`）：

- MIR 只有 `MirType::List(ListTypeRef)`，身份仅元素类型（`mir.rs:86-91`）。`ListNew` 只分配容量，元素数为零（`av.rs:8854`），字面量靠之后的 `ListPush` 填充。数组禁止 push，所以需要专用构造指令。
- ABC 下一个可用类型标签是 25（`abc.rs:284`）；旧家族解码器对未知标签走“未知类型标签”拒绝（`abc.rs:3463`）。线格式家族按 profile 划分，共享 `AVAD` 魔数，靠版本字段互相拒绝（`abc.rs:340`）。
- `abc_verify.rs` 不认识类型标签，只复核信封后转入 `mir_verify`。
- AV 解释器按值分派，数组和列表是同一个 `Value::List`；`ListBuf { id, epoch, cap, elems, elem_gens }`（`contract.rs:753`）。
- `crates/native/src/fingerprint.rs:47-56` 把 List 等类型一律渲染成 `"unsupported"`，新类型不单独处理会撞键；该文件注释记录过两次同类事故。
- 变长操作数的指令有先例：`Call` 的参数表。

## 5. 详细设计

1. **类型**：`MirType::Array(ArrayTypeRef { len: u32, elem: TypeIdx })`。`type_shape` 返回 `None`，`heap_estimate` 归入容器，布局沿用列表的 16 字节对齐 8。元素域复用 `check_element_domain`，错误码 `mir.type.array-elem`。`Array` 是拥有型叶子，资源记录推导把它与 List 同列。
2. **指令**：`ArrayNew { dst: SlotId, array_ty: TypeIdx, elems: Vec<SlotId> }`，操作码 `OP_ARRAY_NEW`。
3. **校验四条规则**（`mir_verify`）：(a) `elems.len()` 等于类型表里的 `len`，每个操作数类型与元素类型等价，拥有型元素移入、Copy 元素复制；(b) `ListNew` 的类型表检查拒绝 `Array`，只有 `ArrayNew` 能定义 Array 类型的槽位；(c) `ListPush/Insert/Remove/Clear` 的基操作数为 Array 时拒绝，`ListGet/ListSet/ListLen` 合法；(d) 数组值的复制、移动、共享、借用只传递句柄。新指令登记到定义、操作数读取、初始化数据流三处匹配。
4. **等价与诊断**：`ty_equiv` 不改（派生 `PartialEq`）。`call_parameter_accepts` 自动获得“`[2]int` 不能传给 `[3]int`”。`type_label` 增加 `array of {n} {elem}`。
5. **所有权格**（`ownership.rs`）：`type_is_owned`、`record_reaches_resource` 加 Array；调用时共享句柄的形参判定与 List 同列；`ArrayNew` 杀掉拥有型元素操作数。
6. **AV 执行**：`ArrayNew` 以 `cap = len` 分配缓冲区并依次放入元素；`ListBuf` 加 `fixed: bool`，列表的改长度指令遇到定长缓冲区报准入违规。槽位占位与入口类型复核认识 Array。
7. **线格式**：新增 `WireFamily::Arrays`（`AVAD` 魔数，版本 6），类型标签 `TY_ARRAY = 25`，操作码 `OP_ARRAY_NEW`。编码器按内容选家族：类型表含 Array 或使用了 `OP_ARRAY_NEW` 的模块编码为版本 6，其余模块保持现有家族、字节不变。解码时元素个数与长度不符即拒绝。相应 profile 的语义版本常量递增。
8. **指纹**：`crates/native/src/fingerprint.rs` 给 Array 独立标签（含长度与元素）；`collections_layout.rs`、`closures_layout.rs`、`crates/av/src/cache.rs` 的类型描述加入长度。
9. **其余后端的拒绝**：AC、A2R、A2Py 的入口在类型表或指令中发现 Array 时给出 `mir.array.backend`（“此后端尚未支持定长数组”），不得降级为 List。
10. **Dyn 与快照**：Array 不在 `dyn_whitelisted` 内；`program_snapshot` 的类型图遍历把 Array 的元素计入。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | add | docs/specs/auto-mir/array-type-and-array-new.md | 无定长数组 → `MirType::Array`、`ArrayNew`、长度不变量四条规则、ABC 家族 `Arrays` v6 与标签 25 | 长度进入类型身份并在 MIR 层证明 | AC-01、AC-02、AC-03 |
| SD-02 | modify | docs/specs/auto-mir/collection-place-profile.md | 类型标签止于 24 → 增 25；线格式家族增 `Arrays` v6 | 线格式契约同步 | AC-03 |

## 6. 测试设计

定向测试放 `crates/av-core` 与 `crates/av` 的现有测试位置，手工构造 MIR（不经源码）。每组给出合法对照与区分性反例。

| 用例 | 判据 | 输入、观察点与期望 |
|---|---|---|
| V-01 | AC-01 | `ArrayNew` 三个 `int` 元素：AV 执行后长度 3、三个元素读回正确；arena 有分配与释放记录，结束时 live 为 0。 |
| V-02 | AC-02 | 反例各一：元素数为 2 对 `[3]int`；某元素类型为 `bool`；`ListNew` 用 Array 类型；`ListPush`、`ListInsert`、`ListRemove`、`ListClear` 作用于数组。期望均被 `mir_verify` 拒绝，带稳定错误码。对照：同程序的 List 版本通过。 |
| V-03 | AC-02 | `[2]int` 实参传给 `[3]int` 形参被拒；`[]int` 传给 `[3]int` 被拒；`[3]int` 传给 `[3]int` 通过。嵌套 `[2][3]int` 由两个行临时量构造，读回六元素；整行替换后新行读回、旧行已释放。 |
| V-04 | AC-03 | 含数组的模块编码为家族 `Arrays`；用旧家族的解码器读被拒；人为把元素个数改错被拒；不含数组的模块编码字节与改动前逐字节相同（取三个现有语料模块做对照）。 |
| V-05 | AC-03 | 指纹：`[2]int`、`[3]int`、`[]int`、`[2]bool` 两两不同（原生指纹与 AV 缓存描述各测一次）。 |
| V-06 | AC-03 | 含数组的模块在 AC、A2R、A2Py 入口得到 `mir.array.backend`，不是成功也不是 List 行为。 |

1. 定向：`cargo test -p ace-av-core --test <新测试文件>` 与 `cargo test -p ace-av --test <新测试文件>`；新文件按各 crate 现有方式注册。
2. 完整组（work 与 merge 各一次，冻结提交上）：`cargo t ace-lowering ace-av ace-native ace-a2x ace-python`，另加 `cargo t ace-artifacts`（线格式变更）。Windows 排除 Linux 与 WSL 用例。
3. 记录发现、运行、条件排除、首败与重放；零选中和包装器成功不能签收。

## 7. 验收标准

- AC-01 · work 提供、review 复核。`ArrayNew` 在 AV 上构造出恰好 N 个元素的数组并正确释放，V-01、V-03 前半。
- AC-02 · work 提供、review 复核。长度不变量四条规则均有区分性反例被 `mir_verify` 拒绝，V-02、V-03。
- AC-03 · work 提供、review 复核。线格式、指纹与其余后端的拒绝面成立，V-04 至 V-06；不含数组的模块行为与字节不变。
- AC-04 · merge。冻结提交上 §6 的完整组通过，SD-01、SD-02 落点确定。

## 8. 执行步骤

获准后在 `D:/autostack/.wt/lang-1355/auto-lang`（分支 `plan-1355-dev`）实施，主检出只做计划簿记。暂存区 `D:/autostack/plan-artifacts/plan-1355/`。

- [✅] T-01 · work · AC-01。`crates/av-core/src/mir.rs`：新增 `MirType::Array`、`ArrayTypeRef`、`MirInstr::ArrayNew`，补 `type_shape`、`heap_estimate`、`can_trap`。`cargo check -p ace-av-core` 通过（其余分支按编译器提示补齐）。
- [✅] T-02 · work · AC-02。`crates/av-core/src/mir_verify/mod.rs`：类型表准入、元素域、`ArrayNew` 的类型规则、改长度指令的拒绝、`type_label`、定义/操作数/初始化数据流登记；`crates/av-core/src/ownership.rs` 的叶子、资源推导、形参判定与 `ArrayNew` 的移动格。
- [✅] T-03 · work · AC-01、AC-02。`crates/av-core/src/av.rs` 的 `ArrayNew` 执行、槽位占位、入口复核；`contract.rs` 的 `ListBuf` 定长标记与改长度指令的运行期拒绝；`layout.rs` 分支；`program_snapshot.rs` 类型图。
- [✅] T-04 · work · AC-03。`crates/av-core/src/abc.rs`：`TY_ARRAY`、`OP_ARRAY_NEW`、`WireFamily::Arrays`（版本 6）、按内容选家族、编码与解码；`contract.rs` 的版本与语义常量。
- [✅] T-05 · work · AC-03。指纹（`crates/native/src/fingerprint.rs`、`collections_layout.rs`、`closures_layout.rs`、`crates/av/src/cache.rs`）与 AC/A2R/A2Py 入口的具名拒绝；新增测试文件覆盖 V-01 至 V-06；按 §6 跑定向测试与完整组。

## 9. 复审记录

2026-12-14 · stage: new | plan_id: PLAN-1355 | plan_revision: 1 | outcome: drafted | next: 待用户确认后 work。依据 [Design 82](../../design/82-fixed-length-array-type.md) 2026-12-14 裁定拆出。未执行实现或测试。
2026-12-14 · stage: work | plan_id: PLAN-1355 | commit: `4813c59d11` | outcome: execution_done | next: 继续 PLAN-1356（B 期），全量回归与独立复审留待三期合并后统一流水线。
- 实测证据（冻结提交 `4813c59d11`）：
  - `cargo test -p ace-av-core --test conformance plan1355_array_mir`：4 passed, 0 failed（V-01 构造/读回/arena live=0；V-02 长度不变量全反例 + List 对照；V-03 实参形参长度与 List/Array 区分 + 嵌套 `[2][3]int` 构造/行替换/PlaceGet 读回/arena live=0；V-04 ABC v6 编码解码 + v3 降级拒绝 + 非数组保持 v3）。
  - `cargo test -p ace-native --test conformance plan1355_array_reject`：2 passed, 0 failed（V-05 `[2]int`/`[3]int`/`[]int`/`[2]bool` 原生指纹两两不同；V-06 原生入口具名拒绝 `MnError::Unsupported("array.backend", ..)`）。
  - `cargo test -p ace-av-core --lib`：133 passed, 0 failed。
- 实现备注：ABC 线格式以 `AVAD` 魔数族 + `ABC_ARRAYS_VERSION = 6` + 原 profile id 标定数组世代（不新增独立 `WireFamily` 枚举值，避免破坏 profile id 透传）；A2R/A2Py 消费语义 `Ty`（尚未有 `Ty::Array`，由 PLAN-1356/1357 接入），本阶段不会接收数组。worktree `lang-1355` 与 `plan-artifacts/plan-1355` 已通过 `wt-guard.ps1` 清理。

2026-12-14 · stage: review-notes | plan_id: PLAN-1355 | outcome: corrected | next: 独立复审时按本条核对。PLAN-1348 D 期执行中对本记录的更正（任务勾选当时写得过满）：
- T-05 写“新增测试文件覆盖 V-01 至 V-06”，实际 AV 侧只有 `plan1355_array_mir` 4 例、原生侧 2 例；V-06 的“各未支持后端具名拒绝”只对 AC 原生入口做了，A2R/A2Py 在本阶段没有可执行的拒绝用例（当时 `Ty::Array` 尚不存在，数组到不了这两个后端）。
- §6 的完整组（`ace-av`/`ace-native`）本阶段未跑，只跑了上面列出的定向用例与 `ace-av-core --lib`。

2026-12-15 · stage: review | plan_id: PLAN-1355 | commit: master `97e543392e` | outcome: archived | next: 无。
- **用户裁定（2026-12-15）**：父计划 PLAN-1348 已归档，其 A/B/C 三期子计划一并归档；最新代码已在 master 综合验证通过，不再全量重测。
- 收口核对（master `97e543392e`）：`ace-av` conformance 的 plan1355/1356 定向用例随 27 例复验通过；`ace-core` lib 185 例通过。本计划自身的未做项已在 2026-12-14 的更正条目列明，不因归档改写。
- 规范落点本次补齐：SD `docs/specs/auto-mir/array-type-and-array-new.md`（新增）。
- 清理：计划文件移入 `docs/plans/archive/`；专树组与暂存区此前已删除。

## 10. 待澄清事项

- `Arrays` 家族的版本号 6 是否与并行计划冲突，T-04 开工时核 `contract.rs` 与 `abc.rs` 的常量现状。
- Dyn 擦除首批不开放数组；若 D 期需要，另议。
