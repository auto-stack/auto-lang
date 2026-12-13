---
plan_id: PLAN-1347
status: drafting
feature_name: readonly-array-slices
author: [Codex]
created_at: 2026-12-13
updated_at: 2026-12-13
plan_revision: 2
supersedes_spec_components: []
new_spec_components: [docs/specs/auto-semantics/array-slices.md, docs/specs/auto-mir/array-slice-lowering.md]
touched_goals: [GOAL-001, GOAL-003]
affects: [auto-semantics, auto-mir, auto-av, auto-ac]
current_step: 0
total_steps: 5
---

# [PLAN-1347] 显式只读借用 `Slice<T>`

## 0. 变更摘要

先为动态数组提供同步、局部、只读的子区间，独立验证不复制元素、视图不逃逸与所有者释放。保留原有可写接口。

## 1. 目标

普通 Auto 单模块与包内可将动态数组的一段传给接收 `Slice<T>` 的同步函数。读取受限于视图边界。仅承诺 int 与 byte 的首批只读元素域，其他元素需单独证明读出与销毁安全。

## 2. 架构方案

从受检 HIR 追踪所有者、偏移、长度和借用终点，贯穿 MIR 校验、AV 运行、AC 降层与 A2R 生成。优先复用已验证的借用通道，不用可扩容 List 假扮视图。若需要新增持久表示，明确更新版本、消费者及拒旧测试。

## 3. 技术栈

Auto 源码、Rust ACE 共享前端、Checked HIR、Typed MIR、AV、AC 与 A2R。Windows x64 MSVC，按 [固定组](../../scripts/test-groups.toml) 和 [公共语料](../../crates/auto-lang/test/cases/language.suite.ad) 验证。

## 4. 需求分析与背景调查

承接 [Design 80 §1–4](../design/80-array-types-and-slices.md) 与 [M3-A 数组类型](../roadmap-v0.6.md#array-types)。[仓库总览](../specs/overview.md)说明多目标职责，旧路径按当前检出核实。r2 以联合 `v0.6-M2` 解引用提交 `cae97b7a8f1d86cdab21446c894b642d15ef9828` 为旧行为基线。复核时主线 `0d166580b3` 相对标签仅改 14 份文档。实施从当时 master 建树，先核 `git diff --name-status v0.6-M2 HEAD`，分别记录标签、实施及验收提交。仅授权在 auto-lang 设计立项，实施待确认。外仓只核对公开调用或接收维护者结果，不改外仓。

前置为 1346 的调用分类与动态类型身份稳定、[1338 P0](../design/strategy/auto-memory-roadmap.md)已核实适用的移动、合流和释放规则。无需等待无关的 P1 压力测量。与 1338 在所有权代码的写入串行。

M2 的 `crates/core/src/source/resolve.rs` 把 Byte、U8 归为 VT::U8。承接 1346 V-09 对 [1305](../../crates/abi/tests/cases/ffi_1c_owned_str_bytes_1305.rs) 的旧接口对照。宿主 ViewBytes 与 OwnedBytes 的有效期、释放方和可传入类型均沿原声明，不从宿主借用推导出源码可以存储或返回 Slice。核 [1337](archive/1337-m2-test-discovery-and-regression-closure.md) 的首次移动判据，1338 的普通 List 借用与新视图分别出证。

[集合 MIR](../specs/auto-mir/collection-place-profile.md)的 Place 有逃逸限制。[AV 所有权](../specs/auto-av/place-ownership.md)含文本视图。两者均不能直接证明数组视图安全。`crates/core/src/source/resolve.rs` 有 resolve_list_method、py_slice_getitem 及元素视图检查。`crates/av-core/src/ownership.rs` 保留跨分支借用来源。先查类型名 Slice 和方法名是否已有用户定义。

## 5. 详细设计

1. 建议 `let s = xs.slice(lo, hi)`，`fn first(s Slice<int>) int`。只接受可追踪的局部数组所有者。接收者、下界、上界按顺序各求值一次，索引单位是元素。`0 <= lo <= hi <= xs.len()`，上界不含。允许空视图。越界沿用数组的受控失败通道，先判界再算偏移。
2. 显式创建，无数组到 Slice 的隐式转换。仅长度、只读索引和同步只读传参。局部视图借用止于定义块退出，直接实参止于调用结束。调用期间保留来源，函数内不能返回、捕获、写入字段或跨异步边界。拒绝视图写入、扩容、同根别名写入、移动、替换和提前释放。分支合流保留所有可能的根。
3. 视图可携带借用描述信息，不复制元素缓冲。三端均检查实际存储来源和释放路径。拒绝伪造来源、错误元素、过期缓存和失配签名。旧文本方法、Python 冒号及正常 List 传参保持。先给出 1346 旧接口的逐项迁移结论。既有可写缓冲和公开 ABI 不切换，不提供可写视图、数组冒号或隐式拷贝。

merge 按本期实测范围更新 Design 80 §3、M3-A 对应行及语言矩阵，独立记录尚未支持的情形。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | add | docs/specs/auto-semantics/array-slices.md | 仅有其他视图规则 → 显式只读数组借用与来源、有效期、诊断 | 区分拥有数组和视图 | AC-01、AC-02 |
| SD-02 | add | docs/specs/auto-mir/array-slice-lowering.md | 无此公共视图合同 → 校验、三端寻址、借用终止及版本边界 | 防逃逸、复制与越界 | AC-02、AC-03、AC-04 |

## 6. 测试设计

下列用例及命令均未执行。work 在 T-01 登记实际入口和新增夹具，用同一源码、独立预期比对 AV、AC 生成并运行的程序、A2R 经 rustc 构建并运行的程序。拒绝例记录首个诊断、源码位置和是否到达下游。review 独立重放区分性反例。

| 用例 | 判据 | 输入、观察点与期望 |
|---|---|---|
| V-01 | AC-01 | [10,20,30,40] 取 [1,3)，局部和跨包调用都读到长度 2、首尾 20 和 30。对 `[7,0,255,128,9]` 的无符号字节取 [1,4)，按 int 观察必须为 0、255、128，分别核 byte 与 u8 拼写。空尾段长度 0。以记次函数核 lo、hi 各调用一次且顺序稳定。 |
| V-02 | AC-01 | 负下界、反向、上界超过长度、极大上界、空段读 0 和上述有效视图读 2 均受控失败，最后一项不能读到原数组的 40。比对失败时点、错误类别和副作用。 |
| V-03 | AC-02 | 跨模块返回局部借用、字段保存、闭包捕获、异步转交、错误元素、索引写和 push 拒绝。普通 List、文本 slice 和 Python 冒号保留原预期，未声明的隐式转换拒绝。 |
| V-04 | AC-02 | 活视图期间经另一绑定或分支修改同根、移动和重绑均拒绝。不同根可改。直接实参在同步调用返回后允许原数组追加，具名视图在定义块内即使已读完仍拒绝同根追加，块退出后允许。伪造不匹配来源或元素的中间表示在首个信任边界拒绝。 |
| V-05 | AC-03 | 运行小段和长段，在 AV 比对所有者存储标识与偏移，AC 与 A2R 用测试限定探针比对底层地址和元素复制计数。全程元素缓冲复制为零。用显式拷贝对照证明探针有辨别力。检查正常及可恢复错误退出无悬挂和重复释放。 |
| V-06 | AC-04 | 旧接口原调用、同名用户定义、新旧签名重编与冷构建对照。若改变产物格式，旧格式拒绝或重建。核生成 Rust 与真实 AC 产物调用，禁止仅以输出值推断零复制。 |
| V-07 | AC-04 | 并列回放 1346 V-09 的原文件读写与新只读视图。旧的拥有数组仍能调用原接口，Slice 不能隐式充当 List 或可写缓冲。原字节序列与分配释放结果不变，不因类型等价改写 Tauri 公开签名。 |

1. `cargo t --list` 核组。定向用 `cargo t ace-source --test-name plan1347`（新增用例注册后），核非零发现。其他组按同法或原入口重放。
2. work 按触面执行完整组 `cargo t ace-source ace-semantics ace-lowering ace-av ace-native ace-a2x ace-python ace-abi`。公共语料运行 `cargo t case-av-language-parity case-ac-language-parity case-a2r-language-parity`，逐格核实选择、实际产物与断言。未接入的新增案例须补注册。若触及语法或序列化，分别补 `ace-syntax`、`ace-artifacts`。
3. merge 在冻结提交执行上述适用并集，按实际触面补组。Windows 排除 Linux 与 WSL，交专机。原平台、ignore、资源限制保持。记录发现、运行、条件排除、首败与重放，分列准备、发现、运行、清理与总耗时。零选中和包装器成功不能签收。批量 `cargo t all` 按主检出里程碑和编号规则另判。

## 7. 验收标准

- AC-01 · work 提供、review 复核。只读区间和边界三端一致，V-01、V-02。
- AC-02 · work 提供、review 复核。正反例证明来源、写冲突和逃逸规则，V-03、V-04。
- AC-03 · work 提供、review 复核。三端均有零元素复制与生命周期的直接证据，V-05。
- AC-04 · work 提供、review 复核。既有调用无静默重绑，缓存版本与 API 分类核清，V-06、V-07。
- AC-05 · merge。冻结提交的 §6 适用组和真实消费者全通过，复审结论、SD 落点、原始失败及解决结果可追溯，路线上只标记已验范围。

## 8. 执行步骤

获准后用 `codex/plan-1347-dev` 和 `C:/Users/zhaop/.codex/worktrees/lang-1347/auto-lang`，按桌面约定关联会话。主检出只做计划簿记。禁止链接，实施和测试在专树。开工登记 `D:/autostack/plan-artifacts/plan-1347/`，按仓规合并时摘要回填、对账清理，移除树前执行 wt-guard。任务跟踪器如可用按原 ID 登记。

- [ ] T-01 · work · 前置见 §4 · AC-04。查 1346、1338 与 `crates/core/src/source/resolve.rs` 的方法分派，核 `crates/av-core/src/mir.rs` 及 `crates/av-core/src/abc.rs` 表示和宿主读写方向。依 §6.1 冻结 V-06、V-07 入口、名称冲突与版本策略。
- [ ] T-02 · work · 依赖 T-01 · AC-01、AC-02。在 `crates/core/tests/cases/` 新增 plan1347 并注册到 `crates/core/tests/conformance.rs`。实现 `crates/core/src/source/resolve.rs` 类型和方法检查，按 §6.1 重放 V-01 至 V-03。
- [ ] T-03 · work · 依赖 T-02 · AC-02。接通 `crates/av-core/src/ownership.rs`、`crates/av-core/src/mir_verify/`、`crates/av-core/src/abc_verify.rs` 的来源校验与失效规则。按 §6.2 检查 V-03、V-04、V-06。
- [ ] T-04 · work · 依赖 T-03 · AC-01、AC-03。沿 `crates/av-core/src/`、`crates/native/src/collections_lower.rs`、`crates/a2x-rust/src/lower_coll.rs` 实现并核三端，按 §6.2 实测 V-01、V-02、V-05。
- [ ] T-05 · work · 依赖 T-04 · AC-04、AC-03。在 `crates/auto-lang/test/cases/language/07_collections/` 与 `crates/auto-lang/test/cases/language/12_ownership/` 增补公共用例，核三端发现和 V-01 至 V-07。按 §6.2 回填 §9 接口表与可用示例。

## 9. 复审记录

2026-12-13 · stage: new | plan_id: PLAN-1347 | plan_revision: 1 | outcome: pass | next: work（待确认及 §4 前置成立）。已核对取号唯一性、YAML、章节、任务与验收引用、固定组定义、文件路径及新增链接。work 回填 §6 命令、提交、用例和结果。review 逐条核 AC、遗漏、兼容、格式、警告和调试残留，记录债务及结论。merge 核 AC-05。各阶段均未执行。

2026-12-13 · stage: new | plan_id: PLAN-1347 | plan_revision: 2 | outcome: pass | next: work（待 1346、1338 P0 相关判据及开工确认）。对比 r1 源码基面 `3cd802b52b`、联合标签及 §4 主线。区分 ABI 借用与源码视图，新增无符号字节和借用终点对照。仅核源码、语料和文档结构。未执行实现或测试，无既有执行证据可复用。

## 10. 待澄清事项

T-01 由语言和所有权维护者核对同名方法、byte 准入及 P0 来源追踪。若需覆盖既有方法、改变公开 ABI 或放宽借用规则，先提交冲突样例及修订方案，确认后再做对应实现。不得退化为临时拷贝。
