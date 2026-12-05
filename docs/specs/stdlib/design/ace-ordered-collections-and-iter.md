# `std.collections_ext` 与 `std.iter`：有序容器、LRU、哈希串表与序列管道（PLAN-1238）

- **状态**：`active`（PLAN-1238 Wave 5-C 交付）
- **模块**：
  - `std.collections_ext`（[collections_ext.at](../../../../stdlib/ace/asm/collections_ext.at)）
  - `std.iter`（[iter.at](../../../../stdlib/ace/asm/iter.at)）
- **层级与约束**：L2 纯 Auto 装配模块，零 `sys.*` 导入、零 OS DLL 依赖，保持 `collections.at` 与 `algo.at` 字节冻结；兼容 `AV`、原生 `AC PE`（`<= 512 KiB`）与 `A2R`（`rustc --edition 2021`）。

---

## 1. `std.collections_ext` 容器布局与复杂度

统一错误码：`CEXT_OK = 0`、`CEXT_ERR_INVALID_ARG = -3`、`CEXT_ERR_OUT_OF_BOUNDS = -4`、`CEXT_ERR_WRONG_KIND = -5`、`CEXT_ERR_EMPTY = -10`、`CEXT_ERR_NOT_FOUND = -11`。

| 容器 | 内部布局（`List<int>`） | 核心 API | 复杂度 |
|---|---|---|---|
| **BinaryHeap** | `[kind=30, is_max, len, k0, v0, ...]` | `heap_new_min` / `heap_new_max`、`heap_push` / `heap_push_kv`、`heap_peek` / `heap_peek_kv`、`heap_pop` / `heap_pop_kv`、`heap_len` / `heap_is_empty` / `heap_clear` | Push / Pop `O(log n)`，Peek `O(1)` |
| **BitSet** | `[kind=31, nbits, nwords, w0, ...]`（每字 16 位纯算术，无位运算符） | `bitset_new`、`bitset_set` / `clear` / `toggle` / `test`、`bitset_count`、`bitset_first_set` / `next_set`、`bitset_union` / `intersect` / `diff` / `xor` | 单点 `O(1)`，集合运算 `O(nbits / 16)` |
| **BTreeMap** | `[kind=32, len, k0, v0, ...]`（按键升序数组 + 二分查找） | `btree_new`、`btree_put` / `get` / `has` / `remove`、`btree_min_key` / `max_key`、`btree_floor` / `ceil`、`btree_range` | Lookup / Floor / Ceil `O(log n)` |
| **LruCache** | `[kind=33, cap, len, head, tail, free_head, hash_cap, hash_off, nodes..., slots...]` | `lru_new`、`lru_put`（`1` 插入 / `0` 更新 / `2` 淘汰）、`lru_get`（提升 MRU）/ `lru_peek`（不改序）、`lru_has` / `remove`、`lru_mru_key` / `lru_key` | 均摊 `O(1)` |
| **StrMap** | `[kind=34, cap, len, tomb, pool_len, 0, 0, 0, slots..., byte_pool...]`（32-bit FNV-1a + 70% 自动重哈希） | `fnv1a_hash_str`、`strmap_new`、`strmap_put_int` / `get_int`、`strmap_put_str` / `get_str`、`strmap_has` / `remove` / `keys` / `clear` | 均摊 `O(1)` |

---

## 2. `std.iter` 序列管道与字符串算法

- **序列管道**：`seq_range(start, stop, step)`、`seq_take`、`seq_skip`、`seq_slice`、`seq_concat`、`seq_zip_pairs`、`seq_sum`、`seq_min`、`seq_max`、`seq_filter_range`、`seq_top_k`（基于最小堆，时间 `O(n log k)`，降序输出前 `k` 大）。
- **有序集合运算**：`set_union_sorted`、`set_intersect_sorted`、`set_diff_sorted`（双指针线性归并去重，`O(|a| + |b|)`）。
- **字符串排序与查找**：`is_sorted_str`、`sort_str_stable`（自底向上迭代归并排序，基于 `std.text.compare`）、`binary_search_str`（`O(log n)` 码点序二分查找）。
- **KMP 子串搜索（码点索引）**：`kmp_find_all`（含重叠匹配，空模式返回空）、`kmp_find_first`、`kmp_count`，时间 `O(n + m)`。

---

## 3. 跨端实测基线（`collections_iter_1238`）

- 验证用例：`experimental/ace/crates/av/tests/cases/collections_iter_1238.rs`（AV / AC PE / A2R 三端一致返回 `1238`，零 `sys.*`，零额外系统 DLL，单测均 `<= 10.0s`）：
  - `collections_iter_1238_v01_collections_ext_av_ac`：`3.197s`，AC PE = `420,864` B（`411.0 KiB <= 512 KiB`）
  - `collections_iter_1238_v02_iter_av_ac`：`2.818s`，AC PE = `224,256` B（`219.0 KiB <= 512 KiB`）
  - `collections_iter_1238_v03_a2r_parity`：`8.011s`（AV/AC/A2R 三端一致 `value:1238`）
