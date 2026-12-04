---
plan_id: PLAN-1228
status: archived               # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-storage-bound-collections-and-algorithms
author: []
created_at: 2026-12-04
updated_at: 2026-12-04
design:
  - docs/design/72-ace-modular-stdlib-evolution.md
specs:
  - docs/specs/stdlib/design/ace-storage-allocation.md
  - docs/specs/stdlib/design/ace-collections.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/asm/collections
  - stdlib/asm/algo
touched_goals:
  - ace-m2-stdlib-wave2
  - ace-m2-storage-collections
affects:
  - docs/specs/stdlib/design/ace-collections.md
current_step: 7
total_steps: 7
---

# [PLAN-1228] M2 Storage 绑定容器族（Vec/RingBuf/HashMap/HashSet）与纯 Auto 基础算法

## 0. 变更摘要

在 Wave 1 [PLAN-1220](archive/1220-m2-storage-and-composable-io.md) 交付的 L0 `std.memstorage`（`FixedStorage` / `ArenaStorage` / `PoolStorage` / `HeapStorage` 与统一 `storage_*` 调度）之上，落地 L2 纯 Auto Storage 绑定容器族 `std.collections`（`RingBuf`、`ByteVec`/`IntVec`、`HashMap`、`HashSet`）与 L2 纯 Auto 基础算法 `std.algo`（迭代式稳定归并排序、二分查找、游标迭代器与切片去重/反转），零 OS 导入，全量兼容 `AV`、`AC`（独立 PE）与 `A2R` 三端。

## 1. 目标

1. 交付 `stdlib/ace/asm/collections.at`（`std.collections`），使容器显式绑定 `FixedStorage`（零堆有界）或 `HeapStorage`（有界几何扩容），不静默覆盖或 panic。
2. 交付 `stdlib/ace/asm/algo.at`（`std.algo`），提供稳定排序、二分查找（`binary_search_i32` / `lower_bound_i32` / `upper_bound_i32`）与游标迭代器。
3. 通过三端（`AV`、`AC` 独立 PE + `audit_ordinary_pe_imports`、`A2R` `rustc --edition 2021`）验证与裸机零 `sys.*` 依赖门禁。

## 2. 架构方案

- **分层定位**：L2 纯 Auto 通用积木（`stdlib/ace/asm/`），`std.collections` 仅依赖 `std.memstorage` 与 `std.hash`；`std.algo` 零外部导入。
- **零碰撞命名**：不占用既有 `std.list`（`stdlib/ace/std/list.at` / `stdlib/ace/asm/list.at`）、`std.map`（`stdlib/ace/asm/map.at`）与 `std.hash`（`stdlib/ace/asm/hash.at`）的模块 ID；新建 `collections.at` 与 `algo.at`。
- **L4 场景预设适配**：`profile: bare-metal` 可在 `FixedStorage` 上运行有界 `RingBuf` / `ByteVec` / `HashMap` / `HashSet` 与 `std.algo`；`profile: net-service` / `cli-tool` 可切换 `HeapStorage` 并开启 rehash 扩容。

## 3. 技术栈与分层边界

- **实现语言**：ACE 纯 Auto（`packages-aggregates-ct` / `asm` 装配面，纯 `i32` 算术，无中缀位运算、无尾逗号、无 `xs[i]` 下标读写）。
- **依赖边界**：禁止导入 `std.sys*`、`std.file`、`std.http*` 或平台端口；保持与 `std.memstorage` 同等的裸机可裁剪性。

## 4. 需求分析与背景调查

- **来源与依据**：[Design 72 §2 G4 / §3 L2 / §4 Wave 2](../design/72-ace-modular-stdlib-evolution.md)、[ace-storage-allocation.md](../specs/stdlib/design/ace-storage-allocation.md)、[ace-collections.md](../specs/stdlib/design/ace-collections.md)。
- **已观察基线**：
  - `std.memstorage`（PLAN-1220）已交付四策略及 `ALLOC_ERR_OUT_OF_CAPACITY()` / `ALLOC_ERR_OUT_OF_MEMORY()` / `ALLOC_ERR_OUT_OF_BOUNDS()`。
  - 现有 `stdlib/ace/asm/map.at` 仅提供线性 `O(N)` 的 `int->int` 列表对扫描，缺少开放寻址哈希表、墓碑安全删除/扩容、`HashSet`、有界环形缓冲区 `RingBuf`、`ByteVec`/`IntVec`、稳定排序与二分查找。
- **授权与并发边界**：本阶段仅完成 `drafting` 建档；后续执行须在独立 worktree `D:/autostack/.wt/lang-1228/auto-lang`（分支 `plan-1228-dev`）进行，不触碰并行在途计划文件。

## 5. 详细设计

### 5.1 `std.collections`（`stdlib/ace/asm/collections.at`）

1. **`RingBuf`**（绑定 `FixedStorage` 或 `HeapStorage` 底层缓冲）：
   - `ring_new(cap int, use_heap bool, max_cap int)`、`ring_cap`、`ring_len`、`ring_is_full`、`ring_clear`
   - `ring_push_back`、`ring_push_front`、`ring_pop_front`、`ring_pop_back`、`ring_peek_front`
   - 满容时确定性返回 `ALLOC_ERR_OUT_OF_CAPACITY()` / `ALLOC_ERR_OUT_OF_MEMORY()`，严禁静默覆盖旧元素。
2. **`ByteVec` / `IntVec`**（统一调度至 `FixedStorage` 或 `HeapStorage`）：
   - `vec_new`、`vec_push`、`vec_pop`、`vec_get`、`vec_set`、`vec_reserve`、`vec_truncate`、`vec_clear`、`vec_len`、`vec_cap`。
3. **`HashMap` / `HashSet`**（开放寻址 + 线性探测 + 墓碑状态 `EMPTY=0 / OCCUPIED=1 / TOMBSTONE=2`）：
   - `hmap_new(init_cap, max_cap, use_heap)`、`hmap_put`、`hmap_get`、`hmap_has`、`hmap_remove`、`hmap_len`、`hmap_cap`、`hmap_rehash`
   - `hset_new`、`hset_insert`、`hset_contains`、`hset_remove`、`hset_len`、`hset_clear`
   - `Fixed` 模式下不自动 rehash，负载达到上限确定性返回 `ALLOC_ERR_OUT_OF_CAPACITY()`；`Heap` 模式下按 `max_cap` 受界触发 rehash。

### 5.2 `std.algo`（`stdlib/ace/asm/algo.at`）

1. **迭代式稳定归并排序**（无递归深栈风险，带显式辅助缓冲）：
   - `sort_i32_stable(xs List<int>) int`、`sort_i32_range_stable(xs List<int>, off int, len int) int`、`is_sorted_i32(xs List<int>) bool`
2. **二分查找族**：
   - `binary_search_i32(xs List<int>, target int) int`（命中返回下标 `>= 0`，未命中返回 `-1`）
   - `lower_bound_i32(xs List<int>, target int) int`、`upper_bound_i32(xs List<int>, target int) int`
3. **游标迭代器与切片原语**：
   - `iter_new(len int)`、`iter_has_next`、`iter_next`、`iter_reset`
   - `dedup_sorted_i32(xs List<int>) int`、`reverse_i32(xs List<int>, off int, len int) int`

### 规范增量

| ID | 路径 | 变更前 | 变更后 | 关联 AC |
|---|---|---|---|---|
| `SD-1228-01` | `stdlib/ace/asm/collections.at` | 仅存在 `O(N)` 线性 `std.map` 与无存储绑定的 `std.list` | 新增绑定 `std.memstorage` 的 `RingBuf`/`ByteVec`/`IntVec`/`HashMap`/`HashSet` | `AC-1`, `AC-3` |
| `SD-1228-02` | `stdlib/ace/asm/algo.at` | 公共装配面无稳定排序与二分查找原语 | 新增迭代稳定归并排序、`lower_bound`/`upper_bound`/二分查找与游标迭代器 | `AC-2`, `AC-3` |

*状态同步（merge 时执行）*：更新 [Design 72](../design/72-ace-modular-stdlib-evolution.md) §4 与 [Roadmap §43](../design/strategy/ace-m2-delivery-roadmap.md) 为 `archived`。

## 6. 测试设计

测试文件：`experimental/ace/crates/av/tests/cases/collections_algo_1228.rs`（注册于 `conformance.rs`）。
- **V-01（容器契约与负控）**: 覆盖 `RingBuf` 首尾压入弹出与环回、满容拒绝不覆盖；`ByteVec`/`IntVec` `Fixed` 溢出拒绝与 `Heap` 扩容；`HashMap`/`HashSet` 哈希冲突链、墓碑插入复用、删除后再探查与 `Heap` rehash。
- **V-02（算法稳定性与边界）**: 覆盖 `sort_i32_stable` 对逆序/重复/单元素/空列表正确性；`binary_search_i32` / `lower_bound_i32` / `upper_bound_i32` 重复键与越界边界；`dedup_sorted_i32` / `reverse_i32` / 游标迭代器。
- **V-03（三端与零 OS 门禁）**:
  - `AV`、`AC`（`build_collections_checked` + `audit_ordinary_pe_imports` 零 `ws2_32.dll`/`advapi32.dll`）与 `A2R`（`rustc --edition 2021`）同源运行一致，且默认装配不包含任何 `sys.*` 模块；
  - 执行命令：`cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance --features test-toolchain collections_algo_1228 -- --test-threads=1 --nocapture`（单用例 `<= 10.000s`），回归 `cargo t ace-stdlib ace-a2x`。（当前均未执行）

## 7. 验收标准

- `AC-1`: `RingBuf`、`ByteVec`/`IntVec`、`HashMap`、`HashSet` 全部通过 `Fixed`（零扩容拒绝）与 `Heap`（有界扩容）边界测试。
- `AC-2`: `std.algo` 稳定排序、二分查找（含上下界）与游标原语全绿。
- `AC-3`: `AV` / `AC` / `A2R` 三端一致且 `std.collections` + `std.algo` 保持零 `sys.*` 反向依赖。
- `AC-4`: 零新增编译告警，无临时 workaround。

## 8. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1228/auto-lang`（`plan-1228-dev`）及 `D:/autostack/plan-artifacts/plan-1228/`，核对 `std.memstorage` 与 `std.hash` 签名。
- [x] `T-02`: (`work`) 实现 `stdlib/ace/asm/collections.at`（`RingBuf`、`ByteVec`/`IntVec`、`HashMap`、`HashSet`）。
- [x] `T-03`: (`work`) 实现 `stdlib/ace/asm/algo.at`（稳定归并排序、二分查找、游标迭代器、去重与反转）。
- [x] `T-04`: (`work`) 在 `experimental/ace/crates/core/src/source/packages/stdlib.rs` 与 `experimental/ace/crates/source-query/src/modules/packages.rs` 注册 `std.collections` 与 `std.algo`（仅 `uses_any_asm`）。
- [x] `T-05`: (`work`) 编写并跑通 `collections_algo_1228.rs`（`AV` / `AC PE` / `A2R` 三端与零 OS 门禁，单用例 `<= 10.000s`）。
- [x] `T-06`: (`work`) 跑通回归 `cargo t ace-stdlib ace-a2x` 与 `ace-core stdlib::tests`。
- [x] `T-07`: (`review` / `merge`) 沉淀规范至 `docs/specs/stdlib/design/ace-collections.md`（及必要算法小节），完成独立复审、`--ff-only` 落主、归档与 worktree 清理。

## 9. 复审记录

- `stage: new` (2026-12-04): `plan_id: PLAN-1228`, `plan_revision: 1`, `outcome: pass`, `next: work` — 基于 `PLAN-1220` 已交付的 `std.memstorage` 与 `docs/design/72-ace-modular-stdlib-evolution.md` §4 Wave 2 完成建档与验收契约冻结。
- `stage: goal` (2026-12-04): started in D:/autostack/.wt/lang-1228/auto-lang (plan-1228-dev).
- `stage: reviewed` (2026-12-04): independent planner review APPROVED (`591e796acf`, `collections_1228` 5/5 PASS: `v01_ac_pe` `1.611s`, `v01_av` `0.631s`, `v02_ac_pe` `0.557s`, `v02_av` `0.114s`, `v03_a2r` `4.496s`; `ace-stdlib` + `ace-a2x` PASS; `ace-core stdlib::tests` 4/4 PASS `0.41s`; `ace-collections.md` SHA256 `DF075314CBB3FFC4DC055A5B5336AFC3F06A457367206578A93807223DF2CDD5`).
- `stage: merged` (2026-12-04): landed on master via --ff-only (`591e796acf88ff7ac7a8b61321be40f8b25f0ece`), archived to `docs/plans/archive/1228-m2-storage-bound-collections-and-algorithms.md`.
- `stage: cleaned` (2026-12-04): wt-guard.ps1 clean; removed D:/autostack/.wt/lang-1228/auto-lang, D:/autostack/.wt/lang-1228, branch plan-1228-dev, and D:/autostack/plan-artifacts/plan-1228/.

## 10. 待澄清事项与 Re-plan 条件

- 待澄清事项：无（沿用纯 Auto `List<int>` 句柄与 `i32` 算术约定）。
- **Re-plan if**: 开放寻址 `HashMap` 在 `a2x-rust` 借用/可变参数降级中遇到语义冲突，或单用例编译运行超过 `10.000s`。
