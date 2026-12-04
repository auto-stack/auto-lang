# ACE L0 内存存储策略与统一调度（`std.memstorage`）

> 路径：共享纯 Auto `stdlib/ace/asm/memstorage.at`
> 状态：active（PLAN-1220 交付）

本规范记录 L0 纯 Auto 内存存储策略与边界契约。所有策略零 OS/平台导入，可在 `AV`、`AC`（独立 PE，无 `ws2_32.dll`/`advapi32.dll`）、`A2R` 与 `A2PY` 四端运行。

## 1. 错误与策略常量

```text
ALLOC_OK()                  -> 0
ALLOC_ERR_OUT_OF_CAPACITY() -> -1   # Fixed / Arena / Pool 固定容量耗尽
ALLOC_ERR_OUT_OF_MEMORY()   -> -2   # Heap 超出 max_cap 预算
ALLOC_ERR_INVALID_ARG()     -> -3   # 非法对齐、负数长度或非法字节值 (<0 / >255)
ALLOC_ERR_OUT_OF_BOUNDS()   -> -4   # 越界索引/切片/槽位
ALLOC_ERR_STALE_OR_FREED()  -> -6   # 已释放、双释放、或 Arena 旧 epoch 访问
ALLOC_ERR_LEAK_DETECTED()   -> -7   # Heap 生命周期结束未释放
ALLOC_ERR_WRONG_KIND()      -> -8   # 策略类型不匹配

STORAGE_KIND_FIXED() -> 1 | STORAGE_KIND_ARENA() -> 2
STORAGE_KIND_POOL()  -> 3 | STORAGE_KIND_HEAP()  -> 4
```

## 2. 四种策略原语

### 2.1 `FixedStorage`（零增长有界存储）

- 布局：`[kind=1, cap, len, closed, bytes[0..cap]]`，`fixed_new(cap)` 一次性预分配后绝不再扩容。
- 入口：`fixed_new(cap)`、`fixed_cap`、`fixed_len`、`fixed_remaining`、`fixed_clear`、`fixed_push_byte`、`fixed_write_slice`、`fixed_get_byte`、`fixed_set_byte`、`fixed_set_len`、`fixed_read_slice`。
- 原子性：`fixed_write_slice` 在写入任何字节前先预校验剩余容量与全部字节范围 `0..=255`；容量不足返回 `ALLOC_ERR_OUT_OF_CAPACITY()` 且保持原长度与内容零变更。

### 2.2 `ArenaStorage`（线性 bump 与 mark/reset）

- 布局：`[kind=2, cap, used, epoch=1, alloc_count, bytes[0..cap]]`。
- 入口：`arena_new(cap)`、`arena_cap`、`arena_used`、`arena_remaining`、`arena_epoch`、`arena_alloc(st, size, align)`、`arena_mark`、`arena_reset_to(st, mark)`、`arena_reset`、`arena_write_at(st, req_epoch, ...)`、`arena_read_at(st, req_epoch, ...)`。
- 规则：`align` 仅接受 `{1, 2, 4, 8, 16, 32, 64}`；`arena_reset` / `arena_reset_to` 递增 `epoch`，旧 `epoch` 读写一律返回 `ALLOC_ERR_STALE_OR_FREED()`。

### 2.3 `PoolStorage`（固定块空闲链表）

- 布局：`[kind=3, block_size, block_count, free_count, head_slot, slot_meta[3*count], data[count*block_size]]`。
- 入口：`pool_new(block_size, block_count)`、`pool_block_size`、`pool_block_count`、`pool_free_count`、`pool_live_count`、`pool_borrow`、`pool_release`、`pool_write_block`、`pool_read_block`。
- 规则：耗尽返回 `ALLOC_ERR_OUT_OF_CAPACITY()`；重复释放或访问已释放槽位返回 `ALLOC_ERR_STALE_OR_FREED()`；释放后可立即被后续 `pool_borrow` 复用。

### 2.4 `HeapStorage`（有界几何扩容与泄漏核验）

- 布局：`[kind=4, cap, len, max_cap, freed, grow_count, bytes[0..cap]]`。
- 入口：`heap_new(init_cap, max_cap)`、`heap_cap`、`heap_len`、`heap_max_cap`、`heap_grow_count`、`heap_is_freed`、`heap_reserve`、`heap_push_byte`、`heap_write_slice`、`heap_get_byte`、`heap_read_slice`、`heap_clear`、`heap_free`、`heap_check_no_leak`。
- 规则：`heap_reserve` 按几何倍增（受 `max_cap` 钳制）扩容；超出 `max_cap` 返回 `ALLOC_ERR_OUT_OF_MEMORY()` 且零部分写入；`heap_free` 标记释放并拒绝二次释放；`heap_check_no_leak` 未释放返回 `ALLOC_ERR_LEAK_DETECTED()`。

## 3. 统一调度面（`storage_*`）

`storage_kind`、`storage_cap`、`storage_len`、`storage_write_slice`、`storage_get_byte`、`storage_read_slice`、`storage_clear` 统一派发至 `FixedStorage` 与 `HeapStorage`，使上层 `std.streamio` 无需硬编码存储策略。

## 4. 验证指针

- `experimental/ace/crates/av/tests/cases/storage_io_1220.rs::storage_io_1220_v01_l0_storage_contracts_av_and_ac_pe`
- `experimental/ace/crates/av/tests/cases/storage_io_1220.rs::storage_io_1220_v03_bare_metal_zero_os_dependency_gate`
