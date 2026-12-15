# auto-ac: 原生后端的定长数组降低（PLAN-1357 / PLAN-1348）

- `MirInstr::ArrayNew` 降低为 `mn_coll_list_new` + 逐个插入 + `mn_coll_array_seal`。
- 集合运行时节点带 `fixed` 标志；`mn_coll_array_seal` 置位后 `insert`/`remove` 返回拒绝码（INDEX = -21）。
- 槽位布局、类型表与指纹（`fingerprint.rs`、`collections_layout.rs`、`closures_layout.rs`）识别 `MirType::Array`，
  `[2]int`、`[3]int`、`[]int`、`[2]bool` 两两指纹不同。
- 单元拆分（`crates/av/src/cache.rs::split_units`）重映射数组类型与 `ArrayNew`，并把它计入所需类型。
