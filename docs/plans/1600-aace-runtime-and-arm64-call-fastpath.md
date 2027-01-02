---
plan_id: PLAN-1600
status: drafting
feature_name: aace-runtime-and-arm64-call-fastpath
author: [Antigravity]
created_at: 2027-01-02
updated_at: 2027-01-02
plan_revision: 1
priority: P0
depends_on: [PLAN-1522]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary]
current_step: 0
total_steps: 6
---

# [PLAN-1600] Phase 1：AACE 运行时热点消噪与 ARM64 直接调用快路径

## 0. 变更摘要

**r1 立项完成（2027-01-02，Phase 0 诊断后第一波最高 ROI 改造，纯 Rust 侧实现、零语言语义/ABC 变更）。** Phase 0 在 Spark `cpu15-18` 对 81 模块 `s-project`（4.39 MB 源码、257 万 AST 行、4,177 MIR 单元）完成三路同口径基线与 23,012 样本 50 Hz 全栈画像，证实：AACE 相对同源 `AA2R + rustc --release` 的代码生成+运行时倍率为 **`3.98×`**（`474.98 s` vs `119.43 s`，MaxRSS `5.81×`），运行时自耗时占总 CPU **`76.79%`**，单次编译触发 **`22.16 亿次`** `mn_coll` 堆分配/释放；其中四大纯 Rust 侧热点占比极高：
1. **`mn_coll_literal`（含栈 `16.04%`）+ `ac_rt_own_from_lit`（`4.22%`）**：常量 `.rodata` 字符串字面量每次都堆分配 `ac_text_runtime` 缓冲与 `Node` 并在 `frame_leave` 释放；
2. **`__aarch64_cas1_acq`（自耗时 `9.77%`）**：`crates/text-runtime` 的 `LedgerGuard::lock()` 在单线程编译期间仍对每次分配/释放执行无条件原子 CAS 自旋锁；
3. **ARM64 `163,280` 处间接 `blr` 跳转桩**：`crates/native/src/emit.rs:1055-1057` 将全部 `ext_funcs` 设为 `colocated = false`，导致 4,177 个函数内 **0 条直接 `bl`**、全为 20 字节内联常量池跳转（白白膨胀 `~2.6 MiB` `.text`）；
4. **`mn_coll_type`（自耗时 `10.36%`）**：内部已通过静态 MIR 校验的函数每次调用仍反复做 8 参数 256-bit 指纹校验。

本案仅在 Rust 侧（`crates/text-runtime`、`crates/collections-runtime`、`crates/native`、`tests/aac-gen1` 范围白名单）落地四项快路径优化，保持 `s.abc` 逐字节一致、所有错误/预算/泄漏/并发负控 100% 等价，将 81 模块冷编单线程耗时压降 **≥35%**。

## 1. 目标

在不改变任何 Auto 语言语义、ABC 字节格式（`s.abc` 100% 逐字节一致）、错误码/陷阱/资源预算（`-22`）/观测事件（`MN-EVT`）/泄漏账本（`MN-COLL live=0`）与 RACE 代码的前提下：
1. 消除单线程态 `text-runtime` `LEDGER_LOCK` 无条件原子 CAS 开销（多线程并发时自动启用完整互斥锁）；
2. 为只读常量 `.rodata` 字符串字面量提供零堆分配、零 `LEDGER_LOCK`、零 `frame_leave` 释放的永生句柄快路径（预算/注入/观测/epoch 激活时自动退回受控路径）；
3. 修复 `crates/native/src/emit.rs` ARM64 直接调用为 `R_AARCH64_CALL26` 直接 `bl`（仅对 `FuncAddr` 取地址函数与数据符号保持 `colocated = false`），消除 `163,280` 处 20 B `blr` 跳转桩；
4. 在不破坏边界类型安全与全部负控的前提下，收敛内部已验证调用路径上的冗余 `mn_coll_type` 校验开销；
5. 81 模块 `s-project` 单线程冷编墙钟较同机同版基线下降 **≥35%**，且 `s.abc` 与全量固定组 100% 一致。

## 2. 架构方案

四项改造解耦清晰、按风险从小到大依次验证，每一项均保留可验证不变量与负控：
1. **单线程 `LEDGER_LOCK` 条件快路径（`crates/text-runtime/src/lib.rs`）**：引入 `static TEXT_MT_ACTIVE: AtomicBool = AtomicBool::new(false)`（或 `pub fn ac_rt_enable_mt()` 由多线程/任务/并发调度入口在首次创建线程前激活，同时对已知并发测试/通道入口显式开启）；当 `!TEXT_MT_ACTIVE.load(Relaxed)` 时 `LedgerGuard::lock()` 跳过 CAS 与 Release store，激活多线程后与原自旋锁完全等价。
2. **静态常量字符串永生句柄（`crates/collections-runtime/src/lib.rs` + `crates/native/src/collections_lower.rs`）**：在 `collections-runtime` 扩展 `Cell`/位标签或静态永生文本节点路径：当进程未激活 `observe`、未设置 `fail_nth`/小预算限制且字面量已静态校验为合法 UTF-8 时，`mn_coll_literal`（或新增静态常量直装指令/快路径）直接构造指向 `.rodata` 切片的永生只读 `TEXT` 句柄——`mn_coll_str_*` / `eq` / `clone` / `share` / `move` / `copy` 透明读取，**跳过 `ac_rt_own_from_lit`、`new_node`、`LEDGER_LOCK` 与 `release_slow` 释放**；任何需要动态克隆/预算/观测/故障注入的契约路径严格保持原语义，确保 `MN-COLL live=0` 与所有资源/预算/UTF-8 负控 100% 通过。
3. **ARM64 `colocated` 精确分级（`crates/native/src/emit.rs::prepare_elf_data`）**：扫描 `ctx.func` 中所有 `InstructionData::FuncAddr` 引用的 `FuncRef` 集合 `addr_taken`；仅对 `addr_taken` 内的 `ext_funcs` 与所有 `global_values` 维持 `colocated = false`（避开 `cranelift-object 0.126` 的 `ADR_PREL_PG_HI21` 缺陷），其余所有直接 `Call` 目标保持 `colocated = true`，生成单条 4 字节 `bl`（`R_AARCH64_CALL26`）。
4. **`mn_coll_type` 热路径收敛（`crates/native/src/collections_lower.rs` + `crates/collections-runtime/src/lib.rs`）**：审计 `mn_coll_type` 的实际调用点（`bind=true` 绑定 vs `bind=false` 复检）及全部类型负控测试；对内部静态已验证的 `bind=false` 参数/借用槽位复用轻量验证或在 `collections-runtime` 提供内联/快速指纹校验（避免每次 8 参数传递 + 完整 bitmap 查找），同时严格保留入口边界、闭包、外部句柄与显式负控测试的全部类型拒绝行为。
5. **实验作用域注册（`tests/aac-gen1/src/bin/gen-next/experiment.rs`）**：在允许列表中追加 `"plan-1600" | "plan-1601" | "plan-1602" | "plan-1603"`，使本波四案均可直接运行标准 `gen-next --experiment-parent`。

## 3. 技术栈

Spark Linux ARM64（Cortex-X925）、Rust `ac-text-runtime`、`ace-collections-runtime`、`ace-native`（Cranelift 0.126）、`ace-aac-bridge`、`gen-next`。禁止修改 RACE 与 Auto 源码语义。

## 4. 需求分析与背景调查

[专项路线 §2/§4](../design/strategy/v06-ace-performance-roadmap.md#wave2) · [Phase 0 报告](../../../plan-artifacts/phase0-cold-profile/phase0-report.json) · [PLAN-1583 报告](../reports/plan-1583.md) · [PLAN-1522 报告](../reports/plan-1522.md)。

- **Phase 0 实测基线（2027-01-02，Spark `cpu15-18`，`master@a17b145802`）**：
  - 81 模块 `s-project`：`AACE = 474.98 s`（`MaxRSS = 1,653.98 MiB`，`MN-COLL allocs = 2,215,665,908`）vs `AA2R+rustc = 119.43 s`（`284.89 MiB`），`s.abc = 8,362,455 B`（`1a78a58027714521...`）逐字节一致。
  - 50 Hz 全栈画像（`23,012` 样本）：`mn_coll_literal` 含栈 `16.04%`、`mn_coll_type` 自耗时 `10.36%`、`__aarch64_cas1_acq` 自耗时 `9.77%`、`ac_rt_own_from_lit` 自耗时 `4.22%`、`mn_coll_frame_open/leave` 自耗时 `11.90%`；`objdump -d` 证实 `compiler-1.elf` 含 `163,280` 处 `blr`、`0` 处 `ac8.*` 直接 `bl`。
- **代码定位**：
  - `crates/text-runtime/src/lib.rs:569-601, 769-850`（`LEDGER_LOCK` / `try_alloc` / `owned_free`）；
  - `crates/collections-runtime/src/lib.rs:1152-1195, 2114-2136, 5050-5096`（`mn_coll_type` / `mn_coll_literal` / `RtGuard`）；
  - `crates/native/src/emit.rs:1048-1064`（`prepare_elf_data`）；
  - `crates/native/src/collections_lower.rs:2275-2285, 2457-2505, 2860-2875`；
  - `tests/aac-gen1/src/bin/gen-next/experiment.rs:386-408`。

## 5. 详细设计

1. **多线程安全守卫**：审查 `crates/text-runtime` 与 `crates/collections-runtime` 全仓所有线程/任务启动点（含 `std::thread::spawn`、Win32/pthread 任务调度、并发通道测试）；凡可能出现跨线程并发访问 `LEDGER` 的路径在线程启动前调用 `ac_rt_enable_mt()`（一次原子 `Release` 置位，不可逆回退），同时在 `LedgerGuard::lock()` 仅当 `!TEXT_MT_ACTIVE.load(Relaxed)` 时走免锁快路径；并新增多线程并发压力单测验证启用后无数据竞争、账本精确平衡。
2. **永生字面量细胞契约**：
   - 在 `collections-runtime` 核对 `Cell` 64 位位模式（现有 `EMPTY=0`、标量 tag、托管句柄对齐位/高位标志），设计不与任何合法堆指针或现有句柄冲突的静态只读文本标识（或直接借用只读静态 `Node` / 只读切片指针编码），确保 `of_kind(bits, TEXT)`、`node(bits)`、`mn_coll_str_*`、`mn_coll_eq`、`mn_coll_share`、`mn_coll_move`、`mn_coll_clone`、`release`、`commit`、`mn_coll_frame_leave` 全部正确识别并免释放。
   - **保守回退条件**：只要满足以下任一条件，立即回退原 `new_node + ac_rt_own_from_lit` 路径：(a) `state().observe == true`；(b) `state().fail_nth != 0`；(c) `ac_text_runtime` 设置了有限预算或故障注入或活跃 epoch；(d) 文本含非法 UTF-8 或 `len == 0` 特殊边界需精确验证。确保全部现有预算、故障注入、观测事件和 UTF-8 校验测试 100% 零改动通过！
3. **ARM64 `colocated` 精确化**：在 `prepare_elf_data` 遍历 `ctx.func.layout` 指令，收集所有 `InstructionData::FuncAddr { func_ref, .. }` 到小集合中；仅对集合内 `FuncRef` 设置 `colocated = false`，其余直接调用保留 `colocated = true`（若原本为 `false` 则显式设为 `true`）。实测 `cranelift-object` 编码、LLD 链接与大镜像（`>10 MiB`）执行稳定性，确认 `compiler-1.elf` 直接 `bl` 占比接近 100%、`.text` 明显收缩。
4. **`mn_coll_type` 内部调用收敛**：先核实 `ace-native` / `ace-collections-runtime` / `ace-av` 中全部依赖 `mn_coll_type` 拒绝的测试（包括错误句柄、跨类型槽位、动态边界、对象/闭包/外置句柄）；对 `collections_lower.rs` 内 `BorrowedParam` 与已静态校验的内部直接调用路径消除冗余重复 `mn_coll_type(bind=false)` 桩（并同步优化 `mn_coll_type` 自身热分支），确保所有类型不匹配负控测试仍精确触发原拒绝码。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| — | none | — | 无公开语言、ABC 或 AQ01/AR01 协议变更；仅优化 `text-runtime` / `collections-runtime` / `native` 内部实现与 ARM64 `bl` 编码 | 保持 ABI、错误语义、预算/观测/并发与 `s.abc` 逐字节等价 | AC-01～AC-05 |

## 6. 测试设计

全部待执行（在专树 `/home/zpm/autostack/.wt/lang-1600/auto-lang` 冻结命令），新单测每例 `≤10 s`：

| 用例 | 入口与反控 | 判定 |
|---|---|---|
| V-01 单测与负控矩阵 | `ac-text-runtime`（单线程免锁 + 多线程并发 `enable_mt` + 预算/注入/epoch 负控）、`ace-collections-runtime`（静态永生字面量读写/相等/克隆/切片/移动/帧释放 + `observe`/`budget`/`fail_nth`/非法 UTF-8 回退负控）、`ace-native`（ARM64 `FuncAddr` 保留 `colocated=false` 而直接 `Call` 生成 `bl` + `mn_coll_type` 错型拒绝负控） | 全部正反例 100% 通过，`MN-COLL live=0`、`arena_live=0`，每例 `≤10 s` |
| V-02 受影响完整固定组 | `cargo test --offline --locked -p ac-text-runtime -p ace-collections-runtime -p ace-native -p ace-aac-bridge -p ace-aac-gen1-conformance` 及 `spark_object_1390` | 全部通过，0 回归，M8 隔离检查全绿 |
| V-03 81 模块冷编同机实测与 50 Hz 复采 | 在专树构建 `runtime-release` 与 `compiler-1.elf`（`gen-next`），在 `cpu15-18` 实测 81 模块 `s-project` 冷编墙钟、`MaxRSS`、`MN-COLL allocs`、`objdump` 直接 `bl` 统计及 50 Hz 复采 | `s.abc` 100% 逐字节一致（`8,362,455 B`），冷编耗时较同机基线降 **≥35%**，`__aarch64_cas1_acq` 与 `mn_coll_literal` 样本显著消减，直接 `bl` 替代 `blr` 桩，`.text` 显著缩小 |

## 7. 验收标准

- **AC-01 · work**：完成 `text-runtime` 免锁快路径、永生常量字符串句柄、ARM64 直接 `bl`、`mn_coll_type` 收敛与 `experiment.rs` 作用域注册，V-01 全部正反例通过（`≤10 s`）。
- **AC-02 · work**：V-02 受影响固定组与 M8 隔离检查全绿，零 RACE 改动。
- **AC-03 · work**：V-03 81 模块 `s-project` `s.abc` 逐字节一致、`MN-COLL live=0`、冷编耗时降 **≥35%**，`.text` 收缩与 50 Hz 热点消减实证完整。
- **AC-04 · review**：独立终审（核对并发/预算/观测/UTF-8/类型安全负控、反汇编 `bl` 与实测数据），产出 `docs/reviews/plan-1600.md`（`verdict: pass`）。
- **AC-05 · merge**：合入 `master`，发布 `docs/reports/plan-1600.md`，更新路线并完成守卫清理。

## 8. 执行步骤

工作树：`/home/zpm/autostack/.wt/lang-1600/auto-lang`，分支：`plan-1600-dev`。

- [ ] T-01（work）：创建隔离工作树并登记 `plan-artifacts/plan-1600`，审计 `text-runtime`/`collections-runtime`/`native` 全部并发、预算、观测与类型负控入口，追加 `experiment.rs` 范围白名单。（AC-01）
- [ ] T-02（work，依赖 T-01）：实现 `text-runtime` 单线程 `LEDGER_LOCK` 条件快路径与多线程 `ac_rt_enable_mt()` 激活点及单测。（AC-01）
- [ ] T-03（work，依赖 T-01）：实现 `collections-runtime` 静态常量字符串永生句柄快路径及全套回退负控与单测。（AC-01）
- [ ] T-04（work，依赖 T-01）：实现 `crates/native/src/emit.rs` ARM64 直接 `bl`（`FuncAddr` 例外）与 `collections_lower.rs` / `collections-runtime` `mn_coll_type` 热点收敛及单测。（AC-01）
- [ ] T-05（work，依赖 T-02..T-04）：执行 V-02 受影响完整固定组与 V-03 81 模块 `s-project` 同机实测 + `objdump` 普查 + 50 Hz 复采，提交证据至 §9。（AC-02, AC-03）
- [ ] T-06（review → merge，依赖 T-05）：独立终审（`docs/reviews/plan-1600.md`）并合入 `master`、发布 `docs/reports/plan-1600.md`、归档与守卫清理。（AC-04, AC-05）

## 9. 复审记录

- `stage: new` | `plan: PLAN-1600 r1` | `outcome: pass` | `next: work` | 语义基线：`master@a17b145802` + Phase 0 实测报告（`23,012` 样本）。已获用户正式立项与 `/goal` 授权。

## 10. 待澄清事项

无阻断待澄清事项。
