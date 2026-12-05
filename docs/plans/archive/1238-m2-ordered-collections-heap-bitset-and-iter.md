---
plan_id: PLAN-1238
status: archived                # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-ordered-collections-heap-bitset-and-iter
author: []
created_at: 2026-12-05
updated_at: 2026-12-05
design:
  - docs/design/74-ace-stdlib-phase2-wave5-to-wave7.md
specs:
  - docs/specs/stdlib/design/ace-ordered-collections-and-iter.md
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/asm/collections_ext
  - stdlib/asm/iter
touched_goals:
  - ace-m2-stdlib-wave5
  - ace-m2-collections-and-iter
affects:
  - stdlib/ace/asm/collections_ext.at
  - stdlib/ace/asm/iter.at
  - experimental/ace/crates/core/src/source/packages/stdlib.rs
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
current_step: 7
total_steps: 7
---

# [PLAN-1238] M2 有序容器、优先队列、位图、LRU、哈希串表与 `std.iter`（Wave 5-C）

## 0. 变更摘要

围绕 [Design 74 §2 Wave 5](../design/74-ace-stdlib-phase2-wave5-to-wave7.md#2-三波演进路线wave-5--wave-7共-9-项) 交付两项纯 Auto 零 OS 依赖 L2 积木（保持既有 `collections.at` 字节冻结）：
1. `std.collections_ext`：`BinaryHeap`（最小/最大堆）、`BitSet`（位集合与位运算）、`BTreeMap`（有序映射 + floor/ceil/区间查询）、`LruCache`（`O(1)` 容量淘汰缓存）与 `StrMap`（FNV-1a 开放寻址哈希 `Str->int` / `Str->Str`）；
2. `std.iter`：序列管道与组合算法（`seq_range`/`take`/`skip`/`slice`/`concat`/`zip_pairs`/`sum`/`min`/`max`/`filter_range`/`top_k`、有序集合并/交/差、稳定字符串排序 `sort_str_stable`/`binary_search_str` 与 KMP 子串搜索）。

## 1. 目标

1. 交付 `stdlib/ace/asm/{collections_ext,iter}.at` 并接入 `stdlib.rs` 注册表，零 `sys.*` 导入。
2. 编写 `docs/specs/stdlib/design/ace-ordered-collections-and-iter.md`，同步六端矩阵与 API 参考手册。
3. 交付 `experimental/ace/crates/av/tests/cases/collections_iter_1238.rs`，完成 AV、原生 AC PE 与 A2R（`rustc --edition 2021`）三端实跑。

## 2. 验收标准

- `AC-1`: `BinaryHeap`/`BitSet`/`BTreeMap`/`LruCache`/`StrMap` 在 AV、AC PE（`<= 512 KiB`、零额外系统 DLL）与 A2R 三端语义一致。
- `AC-2`: `std.iter`（序列管道、`top_k`、集合并交差、`sort_str_stable`/`binary_search_str`、KMP 全量匹配）三端实跑通过。
- `AC-3`: `stdlib_matrix_audit_1235`、`ace-core stdlib::tests`、`gen_ace_stdlib_api_docs.py --check` 与 `cargo t ace-stdlib ace-a2x` 全绿，单测均 `<= 10.0s`。

## 3. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1238/auto-lang`（`plan-1238-dev`）及 `D:/autostack/plan-artifacts/plan-1238/`。
- [x] `T-02`: (`work`) 实现 `stdlib/ace/asm/{collections_ext,iter}.at` 并注册至 `stdlib.rs`。
- [x] `T-03`: (`work`) 编写 `docs/specs/stdlib/design/ace-ordered-collections-and-iter.md`，更新六端矩阵并重生成 API 手册。
- [x] `T-04`: (`work`) 编写 `experimental/ace/crates/av/tests/cases/collections_iter_1238.rs` 并接入 `conformance.rs`。
- [x] `T-05`: (`work`) 跑通 `collections_iter_1238`（AV/AC PE/A2R 三端）与 `stdlib_matrix_audit_1235`。
- [x] `T-06`: (`work`) 跑通 `ace-core stdlib::tests`、`gen_ace_stdlib_api_docs.py --check` 与 `cargo t ace-stdlib ace-a2x`。
- [x] `T-07`: (`review` / `merge`) 完成独立复审、`--ff-only` 落主、归档 PLAN-1238 并更新 Design 74 & Roadmap §44（Wave 5 全收官），清理 worktree。

## 4. 复审记录

- `stage: new` | `plan_id: PLAN-1238` | `plan_revision: 1` | `outcome: pass`
- `stage: work` | `plan_id: PLAN-1238` | `plan_revision: 1` | `outcome: pass`
  - `collections_iter_1238`（`--features test-toolchain`）：**3/3 PASS**（`7.40s`）：
    - `v01_collections_ext_av_ac`：`3.270s`，AC PE = `422,400` B（`412.5 KiB <= 512 KiB`，零 `sys.*`，零额外 DLL）
    - `v02_iter_av_ac`：`2.964s`，AC PE = `224,256` B（`219.0 KiB <= 512 KiB`，零 `sys.*`，零额外 DLL）
    - `v03_a2r_parity`：`7.395s`（`rustc --edition 2021` 冷编译执行，AV/AC/A2R 一致返回 `1238`）
  - `stdlib_matrix_audit_1235`：**3/3 PASS**（`2.33s`，`modules=63`，`V-01 2.329s` / `V-02 0.003s` / `V-03 0.086s`）
  - `ace-core --lib stdlib::tests`：**4/4 PASS**（`0.54s`）
  - `gen_ace_stdlib_api_docs.py --check`：**PASS**（`68,056` bytes）
  - `cargo t ace-stdlib ace-a2x`：**PASS**（exit `0`）
  - `collections.at` / `algo.at` 字节冻结零改动。
- `stage: review+merge` | `plan_id: PLAN-1238` | `plan_revision: 1` | `outcome: pass (R1 NEEDS_FIX -> fixed & re-verified)`
  - 独立只读复审（`15723a7c-1854-49cb-91f8-f18552938d42`）指出 `lru_hash_i32` 在 `|k| >= 810` 时 `i32` 乘法溢出；已改为 `i64` 安全取模并在 `V01` 补充 `100000` / `-99999` 键实测，重跑 `collections_iter_1238`（3/3）、`stdlib_matrix_audit_1235`（3/3）、`ace-core stdlib::tests`（4/4）与 `gen_ace_stdlib_api_docs.py --check` 全绿。
