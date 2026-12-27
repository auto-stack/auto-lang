---
plan_id: PLAN-1501
status: archived
feature_name: "M7 B2 · AAC Spark ARM64 6 项桥/Worker 车道清零与 Gen1 CL 语义清债"
author: [Antigravity]
created_at: 2026-12-26
updated_at: 2026-12-27
plan_revision: 2
priority: P0
depends_on: [PLAN-1496, PLAN-1497]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-native]
current_step: 6
total_steps: 6
---

# [PLAN-1501] M7 B2 · AAC Spark ARM64 6 项桥/Worker 车道清零与 Gen1 CL 语义清债

## 0. 变更摘要

依据 `PLAN-1496` 在 Spark Linux ARM64 上实测摸底的精确分桶基线（`169 PASS / 40 FAIL / 136 named_gap / 407 adapter_error = 752 required`），在 **Gen1 单代** 上分两阶段打通 AAC 在 Spark ARM64 上的完整桥/Worker 车道与原生静态语言支持面（CL）：
1. **阶段一（解封 407 项 `adapter_error` → `0`）**：补齐全部 6 项 Spark ARM64 桥/Worker 车道（`Domains::spark` `NativeCollections` 163 & `NativeHostedCollections` 139 + freestanding AArch64 `NativeScheduler` 协程、`linux_lang.rs` 非 `i32/bool` 标量与浮点/`fmod` `D-1375-02` 64、`gen1-worker.rs` Spark 多文件工程 30、Spark `scalar-trap` 1..=9 证据通道 6、Spark 1093 provider 布局对齐 5）；
2. **阶段二（推进静态 AAC CL 语义清债与 1338/AMP 达标）**：逐桶修复 `aac/` 源语义/类型/绑定/HIR/MIR 缺口（数组与切片、`objects-null` 静态子集、溢出与浮点边界、`json-csv` 纯 Auto 标准库接枝、闭包、命名参数、异常与 AMP 编译期宏），将 Spark Gen1 单代实测推进至 **`635 PASS / 31 FAIL / 86 named_gap (67 AC-SCOPE-PYTHON + 19 non-Python) / 0 adapter_error`**（较基线净增 `+466 PASS`、较 Windows `PLAN-1375` 基线高 `+82 PASS`、**`0` 编译期误接受（0 false-accept）**、**`0` 回归**），并对剩余 `50` 条非 Python 非 PASS 行按独立复审取证完成具名裁定与分流（`42` 条规范/配置/跨计划边界 + `8` 条具名静态 AAC 语义/HIR 债务）。Spark 三代链（`Gen1 → Gen2 → Gen3`）逐行 CL 认证交接至 **`M7-C1`**。

## 1. 目标

1. 将 Spark ARM64 Gen1 单代 `gen1_cl_matrix_replay`（`752 required = 685` 原生适用 + `67 AC-SCOPE-PYTHON`，`reused_rows = 0`）的 **`adapter_error` 从 `407` 清零至 `0`**，关闭 **`D-1375-02`（`fmod`/`fmodf`）**，全量可适用原生静态 CL 推进至 **`>= 635 PASS`** 且 **`0` 编译期误接受（0 false-accept）**、**`0` 回归**；
2. 对剩余全部 `50` 条非 Python 非 PASS 行提供逐行独立裁定与具名去向（`42` 条规范/配置/跨计划边界 + `8` 条具名静态 AAC 债务），`67` 项 `AC-SCOPE-PYTHON` 沿 `PLAN-1164` 完整保留；
3. 验证 Spark `debug`（16 MiB `verify_abc` 预算内）与 `release`（含静态 ELF64 Boot 映像）均可完整自编译，**1338 内存安全（21/21）**、**AMP 编译期（`ace-source-cte` 57/57）** 与全部受影响固定组全绿；
4. **明确分期边界**：本计划覆盖 **Gen1 单代 Spark CL**，Spark 三代链（`Gen1 → Gen2 → Gen3`）与生成式前端结合后的全量 CL/CS/AMP/1338 认证正式交接至 **`M7-C1`**（`PLAN-1504`）。

## 2. 架构方案

1. **Spark ARM64 桥/Worker 6 车道打通**：
   - `crates/aac-bridge/src/protocol.rs` & `execution.rs` + `crates/native/src/collections_lower.rs` + `crates/collections-runtime/src/{lib.rs,sched.rs}`：在 `Domains::spark` 启用 `Mode::NativeCollections`、`Mode::NativeHostedCollections` 与零 libc Freestanding AArch64 `NativeScheduler` 协程；
   - `crates/native/src/{linux_lang.rs,emit.rs,lower.rs,typed_entry.rs,console.rs}` + `crates/text-runtime/src/lib.rs`：解除 `mn.unsupported.scalar` 的纯 `i32`/`bool` 限制，开放全宽度整数/浮点/有状态全局并接入 `fmod`/`fmodf`（关闭 `D-1375-02`）与 `1..=9` trap shim；
   - `tests/aac-gen1/src/bin/gen1-worker.rs` + `crates/auto-test-cases/src/ac_gen1.rs`：开放 Spark 多文件工程（`AAC1047_SYS_TARGET=Linux`）、结构化 `scalar_trap` 证据回传、Spark 1093 provider `nested/<provider>.descriptor.json` 布局对齐，以及不篡改源身份的纯 Auto `std.json`/`std.csv` 接枝。
2. **AAC 语义与 HIR/MIR 逐桶清债**：在 `aac/{semantics,hir}/`（冻结不修改 `aac/syntax/`、`tests/aac-syntax/`、`grammars/`、`crates/auto-lang/test/cases/`）修复数组/切片、对象/空值静态子集、闭包、命名参数、异常与 AMP 宏缺口，同时确保所有负例（含固定数组 push 越界/无 `.move` 与闭包借用逃逸）均在编译期严格拒绝（`0` false-accept）。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Rust（`ace-aac-bridge`、`ace-native`、`ace-collections-runtime`、`ace-text-runtime`、`auto-test-cases`、`tests/aac-gen1`）与 Auto（`aac/`）。保持默认 RACE 与 `aace-dev` 只读。

## 4. 需求分析与背景调查

- [M7 基线台账](../guides/m7-bootstrap-inventory.md)（`PLAN-1496` 实测 752 行完整分桶） · [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md#batch2) · [1143/1375 认证基线](../specs/auto-ac/aac-certification.md) · [Round 1 独立复审](../reviews/plan-1501.md)

## 5. 详细设计

1. 先落地 6 项 Spark 桥/Worker 车道并重跑全量 `gen1_cl_matrix_replay`，验证 `adapter_error` `407 → 0`。
2. 逐桶修复 `aac/` 可适用静态语义/HIR 缺口并消除所有编译期误接受（`0` false-accept），复核 `debug` 与 `release`（含静态 ELF64 Boot）双模式自编译。
3. 全量实跑 Spark Gen1 单代 `gen1_cl_matrix_replay`（`reused_rows = 0`），核对 1338 内存安全（21/21）、AMP（`ace-source-cte` 57/57）与全部受影响固定组全绿。

### 5.1 剩余 50 条非 Python 非 PASS 行的批准裁定边界与具名债务登记（r2 冻结）

以下分桶与 Round 1 独立复审 [plan-1501.md §4](../reviews/plan-1501.md) 逐行一致，严禁粉饰为 PASS：

1. **A 类 · 规范 / 配置文件 / 跨计划边界（共 `42` 条 = `31 FAIL` + `11 named_gap`）**：
   - **`D-M7-CL-DIAG-TAXONOMY`（`27 FAIL`）**：全部 27 条非法程序均已在编译期真实拒绝（`0` false-accept）；差异仅在 AV 诊断阶段/码与被 `ace-aac-gen1-conformance` / `ace-aac-syntax-conformance` 锁定的 AAC 契约码（`bind.unresolved` / `type.operator` / `mir.base-profile` 等）体系不同；归口 **M8 跨套件诊断映射协议**。
   - **`D-1144-01` / `1142 r5`（`4 FAIL` + `5 named_gap` = `9` 条）**：`objects-null` 动态 `DynValue` / `auto-script` 运行期对象模型与循环检测；归口 **`D-1144-01` / M8 动态对象通道**。
   - **`D-M7-CL-WHILE-SYNTAX`（`3 named_gap`）**：冻结 `aac/syntax/` 缺 `while` 关键字（`av.parity.1358.short-circuit-rhs-count`、`lang.01_controls_{090,100}_while_*`）；归口 **`M7-C1` 生成式前端切入后与文法演进**。
   - **`D-M7-CL-PROFILE-OUT`（`2 named_gap`）**：`hir.test.trace.v1`（`av.parity.1085.diamond-initializer-order`）与 AGE `gen1.nodes`（`av.parity.1095.node-ordinary-coexist`）属 AAC 配置文件域外能力。
   - **`D-M7-CL-COMPETING-ENTRIES`（`1 named_gap`）**：`av.parity.1362.entry-script-coexists-main` 与 `tests/aac-syntax/tests/aac1050_mir.rs:116`（`competing_entries_error`）显式冲突，保留至 M8 入口语义统一裁定。
2. **B 类 · 具名静态 AAC 语义/HIR 延后债务（共 `8` 条 `named_gap`，正式分流至 M8 静态语言完备度计划，关闭条件均为在 `gen1_cl_matrix_replay` 转为 PASS 且零回归）**：
   - **`D-M7-B2-01`（1 条）**：`av.parity.1122.legacy-global`（跨模块 `u64` 顶层全局初始化 `hir.unsupported`）。
   - **`D-M7-B2-02`（1 条）**：`av.parity.1372.cross-call-finally-cleanup`（跨调用 `mut` 记录 `finally` 清理 `resource.semantic`）。
   - **`D-M7-B2-03`（2 条）**：`av.parity.1089.module-owned-variant-list`、`av.parity.1089.module-generic-record-items`（跨模块 `~Iter` 变体列表载荷与泛型记录元素）。
   - **`D-M7-B2-04`（3 条）**：`av.parity.1088.cross-module-record-template-method`、`av.parity.1364.multi-bound-nested-record`、`av.parity.1364.inherited-bound-nested-record`（跨模块泛型记录方法与多/继承 spec 约束嵌套记录）。
   - **`D-M7-B2-05`（1 条）**：`legacy.23_actor.012_external_enum_msg`（actor 外部带载荷枚举消息 `hir.type`）。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-certification.md` | Before: Spark ARM64 Gen1 CL 基线 `169 PASS / 40 FAIL / 136 named_gap (67 Python + 69 non-Python) / 407 adapter_error`；After: Spark ARM64 **Gen1 单代** 实测推进至 **`635 PASS / 31 FAIL / 86 named_gap (67 AC-SCOPE-PYTHON + 19 non-Python) / 0 adapter_error`**（6 项桥/Worker 车道全清零、`D-1375-02` `fmod`/`fmodf` 关闭、0 编译期误接受、1338 21/21 与 AMP 57/57 全绿），具名登记 42 条规范/跨计划边界与 8 条静态 AAC 语义/HIR 债务（`D-M7-B2-01..05`），Spark 三代全量 CL 认证正式交接至 `M7-C1` | 诚实精确沉淀 M7-B2 Spark ARM64 Gen1 CL 实测基线与交接边界 | AC-01, AC-02, AC-03 |

## 6. 测试设计

- V-01 / AC-01：6 项 Spark 桥/Worker 车道打通，`gen1_cl_matrix_replay` `adapter_error == 0`，`D-1375-02`（`fmod`/`fmodf`）关闭（`float-boundaries` 5/5 PASS），`overflow-traps` 10/10、`1093` 5/5、`json-csv` 11/11、`evaluation-macros` 26/26 全绿。
- V-02 / AC-02：Spark ARM64 **Gen1 单代** 全量 `gen1_cl_matrix_replay`（`reused_rows = 0`）达到 **`>= 635 PASS / <= 31 FAIL / <= 86 named_gap (67 AC-SCOPE-PYTHON + <= 19 non-Python) / 0 adapter_error`**，所有负例 `0` 编译期误接受，相对基线与阶段一 `0` 回归，且 §5.1 的 42 条裁定边界与 8 条具名债务逐行对账一致；1338 内存安全（21/21）与 AMP（`ace-source-cte` 57/57）全绿；`debug`/`release`（含静态 ELF64 Boot）双模式制备通过。
- V-03 / AC-03：受影响固定组并集（`ace-aac-bridge`、`ace-aac-gen1` + `spark_gen1` debug/release、`ace-semantics`、`ace-foreign-contract`）与 `aace-module-dependencies.py --check` 全绿。

## 7. 验收标准

- AC-01 · work：Spark ARM64 `adapter_error` 从 407 清零至 0，6 项桥/Worker 车道与 `D-1375-02`（`fmod`/`fmodf`）实测全绿。
- AC-02 · work：Spark Gen1 单代全量 CL 达到 `635 PASS / 0 adapter_error / 0 false-accept / 0 regression`，§5.1 剩余 50 行具名边界/债务与 1338（21/21）/AMP（57/57）全绿，Spark 三代 CL 明确交接 `M7-C1`。
- AC-03 · work：受影响固定组零回归，零删改测试语料，零触碰禁改路径。
- AC-04 · review / merge：独立复审验证 `plan_revision: 2` 合同、`SD-01` 口径与已验实测一致并签发 `pass`，合入 `master`、沉淀 `SD-01`、发布报告并归档清理。

## 8. 执行步骤

- [x] T-01 work · 接 `PLAN-1497` 归档基面，补齐 `Domains::spark` 集合/宿主/调度车道、`linux_lang` 全标量+浮点 `fmod`、`gen1-worker` 多文件与 trap 通道及 1093 provider 路径，将 `adapter_error` 407 清零。
- [x] T-02 work · 逐桶修复 `aac/` 的数组/切片、`objects-null` 静态子集、闭包、命名参数、异常与溢出/浮点缺口，消除全部编译期误接受（0 false-accept）。
- [x] T-03 work · 补齐 `json-csv` 纯 Auto 标准库接枝与 AMP 宏缺口，验证 1338 内存安全（21/21）与 AMP（57/57）全绿。
- [x] T-04 work · 全量重跑 Spark ARM64 Gen1 `gen1_cl_matrix_replay`（`reused_rows = 0`）与全部受影响固定组，提交专树 `plan-1501-dev`。
- [x] T-05 review · 同树独立复审全量回执、分桶裁定、负控与固定组，提交 `docs/reviews/plan-1501.md`（Round 1 `needs_replan` 后经 `r2` 聚焦复审转 `pass`）。
- [x] T-06 merge · 变基跑通冻结并集，合回 `master`，沉淀 `SD-01`，发布报告并归档清理。

## 9. 复审记录

- `stage: new` · `PLAN-1501 r1` · `outcome: pass` · `next: work`（待 `PLAN-1497` 归档后立即启动）。
- `stage: final` · `round: 1` · `PLAN-1501 r1` · `outcome: needs_replan`（`5a2532fe4b`，受审实现 `5ccf5156e7`）：独立重建 `debug`/`release` + Boot、全量 752 行 CL 复跑（`635 PASS / 31 FAIL / 86 named_gap / 0 adapter_error`，0 差异/0 误接受/0 回归）及全部 11 组 AC-02/AC-03 门禁均通过；因 `r1` §5 `SD-01` 与 §1 `685/685` / 三代 CL 口径宽于实测边界，退回做有界 `plan_revision: 2` 定界修订（代码无需回滚）。
- `stage: new (replan)` · `PLAN-1501 r2` · `outcome: pass` · `next: review (focused round 2)`：按 Round 1 逐行取证完成 §0/§1/§5.1/`SD-01`/§6/§7 定界修订（锁定 Gen1 单代 `635 PASS / 0 adapter_error`、42 条规范/跨计划边界与 `D-M7-B2-01..05` 8 条具名债务、Spark 三代 CL 交接 `M7-C1`），提交 `plan-1501-dev` 进入 Round 2 聚焦终审。
- `stage: final` · `round: 2` · `PLAN-1501 r2` · `outcome: pass`（`09fcd17ce4` / 变基 `ecca812cbd`，零代码漂移）：确认全部 4 项 Round 1 阻塞项均在 `r2` 闭合，变基后双模式 `prepare-gen1`（含 Boot）与冻结固定组并集（`ace-aac-bridge`/`ace-semantics`/`ace-foreign-contract`/`ace-aac-gen1-conformance`/`spark_gen1`）全绿；已合入 `master`、沉淀 `SD-01` 至 `aac-certification.md`、更新债务台账、发布报告并归档清理。

## 10. 待澄清事项

无阻断项；`67` 项 `AC-SCOPE-PYTHON` 保持 `PLAN-1164` 边界，42 条裁定边界与 8 条静态债务按 §5.1 明确分流，Spark 三代全量 CL 认证归 `M7-C1`。
