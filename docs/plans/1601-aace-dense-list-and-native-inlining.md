---
plan_id: PLAN-1601
status: drafting
feature_name: aace-dense-list-and-native-inlining
author: [Antigravity]
created_at: 2027-01-02
updated_at: 2027-01-02
plan_revision: 1
priority: P0
depends_on: [PLAN-1600]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary]
current_step: 0
total_steps: 6
---

# [PLAN-1601] Phase 2：`List<int>` 紧凑快路径、`paged` 去 Place 与原生层小函数内联

## 0. 变更摘要

**r1 立项完成（2027-01-02，紧接 PLAN-1600）。** Phase 0 实测显示：即使完成 Phase 1，剩余代码生成+运行时差距的核心集中在两大结构性瓶颈：
1. **托管 `List` 与 `paged_*` 访问开销（`35.52%` 含栈、`11.06%` `mn_coll_place_get/mint`、`11.20%` `mn_coll_list_*`、MaxRSS `5.81×`）**：[paged.at](../../../plan-artifacts/phase0-cold-profile/plan-1520/gen/compiler-1/s-project/paged.at#L64-L74) 的 `paged_get(p, i)`（`p.get(i / 32768).get(i % 32768)`）每次读取一个整数都要经历外层 `place_mint + place_get` 与内层 `list_get` 多次 C-ABI 调用，且标量 `List<int>` 每元素分配 `24 B`（`16 B Cell + 8 B gen`）并执行 `reject_value_cycle`；
2. **零跨函数内联**：`compiler-1.elf` 中 `555` 个 Auto 函数 `≤25` 指令（含 `paged_get`/`paged_len`/`ast_stride`/`ast_parent`/`kind_code`/`row_count` 等极热小封装），因单单元隔离发射全部走跨函数调用与完整序言/尾声。

本案在 Rust 原生层与集合运行时实施：(a) 标量 `List<int>`/`List<i64>`/`List<bool>` 紧凑存储（`8 B/elem`，免 `gens[]` 与循环检测）+ 热操作快路径；(b) 嵌套只读 `List` 链式读取消除 `mn_coll_place_mint/get` 临时句柄与冗余 `frame_open/leave`；(c) 在 `crates/native` / `aac-bridge` 原生代码生成层对只读/纯标量热小函数实施确定性内联（**对 `s.abc` 体积增加 0 字节**）。目标将单线程 81 模块冷编压至接近 `AA2R + rustc --release` 水平（并大幅降低 `MaxRSS`）。

## 1. 目标

在不改变任何 Auto 语言语义、ABC 格式与 `s.abc ≤ 8 MiB` 约束（`s.abc` 保持逐字节一致）、不放宽越界/代际/所有权/预算检查的前提下：
1. 标量 `List` 采用紧凑 8 B/elem 存储与快路径读写，显著降低 `MaxRSS`（目标降幅 **≥40%**）与 `mn_coll_list_*` CPU 占比；
2. 消除 `p.get(a).get(b)` / `p.get(a).len()` 等嵌套只读链式访问对 `mn_coll_place_mint`/`mn_coll_place_get` 及非必要托管帧的依赖（攻击 Phase 0 中 `11.06%` 的 `place_get/mint` 与 `paged_*` `35.5%` 热点）；
3. 在原生代码生成层实现小函数跨单元内联（保持 L3 `fn_cache` 键包含被内联体摘要，确保缓存精确失效且不增加 `s.abc` 字节数）；
4. 在 PLAN-1600 基线上将 81 模块 `s-project` 单线程冷编再降 **≥25%**，全量固定组与 `s.abc` 逐字节一致。

## 2. 架构方案

1. **标量 `List` 紧凑布局与内联/快速访问（`crates/collections-runtime` + `crates/native/src/collections_lower.rs`）**：
   - 在 `collections-runtime` 中识别标量元素列表（无嵌套堆所有权、无需 `reject_value_cycle`、当无活跃 `View`/借用切片时免每元素 `gens[]` 维护或按需延迟分配 `gens`），将标量 `List` 载体压缩为紧凑 8 字节槽（或 `i64` 载荷数组），仅在 `View`/Slice 借用创建时按需物化/校验代际；
   - 在 `collections_lower.rs` 中对静态已知的 `List<int>` `len`/`get`/`set`/`push` 发射轻量快速路径（越界/失效/资源上限/观测态走冷路径陷阱或回退原函数，100% 保持原错误码与 `Invoke` 语言错误传播）。
2. **嵌套列表直读与无帧借用路径（`crates/collections-runtime` + `crates/native/src/collections_lower.rs`）**：
   - 对 `ListGet` 结果仅作为下一条 `ListGet`/`ListLen` 接收者且不逃逸的模式（如 `paged_get` 的 `p.get(q).get(r)` 与 `paged_len` 的 `p.get(last).len()`），直接融合为单步嵌套直读（无需 `mn_coll_place_mint` + `mn_coll_place_get` + scratch 槽），使 `paged_get`/`paged_len` 满足 `needed_scratch == 0` 进而自动落入 PLAN-1583 `is_frameless_unit` 免帧快路径！
3. **原生层确定性小函数内联（`crates/aac-bridge` + `crates/native`）**：
   - 在 `aac-bridge` 加载整份 `LoadedModule` 后，提取满足严格内联白名单的被调函数（小体量 MIR、无 `lang_err`、无递归、无闭包捕获、仅纯标量或只读容器直读，如 `paged_get`/`paged_len`/`ast_stride`/`ast_parent`/`kind_code`/`row_count`）；
   - 在 `collections_lower.rs` 中将白名单小函数的调用直接内联到调用方 MIR/Cranelift IR（并把被内联体的内容摘要纳入调用方 L3 `fn_cache` 键，确保单函数体编辑时调用方精确失效，同时对 `s.abc` 零字节影响）。

## 3. 技术栈

Spark Linux ARM64、Rust `ace-collections-runtime`、`ace-native`、`ace-aac-bridge`、`ace-aac-gen1`。

## 4. 需求分析与背景调查

[专项路线 §2/§4](../design/strategy/v06-ace-performance-roadmap.md#wave2) · [PLAN-1600](./1600-aace-runtime-and-arm64-call-fastpath.md) · Phase 0 画像。

- Phase 0 `23,012` 样本显示：`auto:app.paged.paged_get`（17.90%）、`auto:app.paged.paged_len`（6.94%）、`aace_frontend_rt.paged_*`（8.16%）合计占 `35.52%`；其中 `mn_coll_place_get/mint` 占 `11.06%`（99.2% 来自 `paged_get`/`paged_len`），`mn_coll_list_*` 占 `11.20%`；AACE `MaxRSS = 1,653.98 MiB` 为 `AA2R+rustc`（`284.89 MiB`）的 `5.81×`。
- `paged_get` 反汇编证实其因 `p.get(i/32768)` 产生临时 Place 槽，被迫进入 `mn_coll_frame_open(2)` + `mn_coll_type` + `place_mint` + `place_get` + `list_get` + `frame_leave` 的重路径。

## 5. 详细设计

1. **标量列表紧凑布局不变量**：严格审计 `crates/collections-runtime/src/lib.rs` 中 `Node`、`Cell`、`View`/`Slice` 代际检查（`plan1347` 越界/失效/只读负控）、`MAX_LIST_ELEMS=65536` 上限陷阱、预算（`-22`）与 `MN-EVT` 观测；标量紧凑列表在创建 `Slice`/`View` 时保持精确代际语义，销毁时 `arena_live == 0` 且 `MN-COLL live == 0`。
2. **嵌套列表融合与免帧判定**：在 `collections_lower.rs` 新增静态数据流检查，仅当中间 `ListGet` 结果为单次使用、紧邻消费于 `ListGet`/`ListLen`、无中间可能修改容器的调用或存储、且不在 `Invoke` 异常槽逃逸时执行直读融合（越界时精确触发与原两步一致的陷阱/语言错误）。融合后重新计算 `needed_scratch` 使 `paged_get`/`paged_len` 自动免帧。
3. **跨单元小函数内联与 L3 缓存一致性**：在 `aac-bridge` 构建不可变内联表（按 `SymbolId`/函数名索引，严格限定指令数阈值与无副作用/无递归条件）；将每个调用方实际内联的被调函数体 SHA-256 列表混入 `fn_cache` 缓存键；L3 单测必须验证：修改被内联小函数体时，调用方 L3 缓存精确未命中并重发射，不复用过期 `.o`。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| — | none | — | 无公开语言或 ABC 协议变更；L3 `fn_cache` 内部键混入内联依赖摘要并升级内部域版本/键前缀避免旧缓存串用 | 保持 `s.abc` 逐字节一致与 L3 精确失效 | AC-01～AC-05 |

## 6. 测试设计

| 用例 | 入口与反控 | 判定 |
|---|---|---|
| V-01 紧凑列表、融合与内联单测 | `ace-collections-runtime`（标量列表 8B 紧凑读写、越界、`MAX_LIST_ELEMS`、`View`/`Slice` 代际失效、预算 `-22`、泄漏为 0）；`ace-native`（嵌套直读融合正反例、`paged_get` 0 `place_mint/get` & 0 `frame_open`、越界陷阱一致）；`ace-aac-bridge`（内联正例 + 递归/大函数拒绝 + 修改被内联体触发调用方 L3 缓存精确失效） | 全绿，每例 `≤10 s` |
| V-02 受影响完整固定组 | `ace-collections-runtime`、`ace-native`（含 `spark_object_1390`）、`ace-aac-bridge`、`ace-aac-gen1-conformance`、`plan1346/1347` 切片与动态数组用例 | 全绿，0 回归 |
| V-03 81 模块冷编与内存实测 | Spark `cpu15-18` 同机实测 81 模块 `s-project` 冷编墙钟、`MaxRSS`、`MN-COLL` 统计与 50 Hz 复采 | `s.abc` 100% 逐字节一致；冷编较 PLAN-1600 再降 **≥25%**；`MaxRSS` 较 Phase 0 降 **≥40%**；`mn_coll_place_get/mint` 样本基本清零 |

## 7. 验收标准

- **AC-01 · work**：标量列表紧凑布局、嵌套直读融合与原生层小函数内联全部实现，V-01 单测与反控全绿。
- **AC-02 · work**：V-02 固定组与 L3 缓存失效负控全绿，零 RACE 改动。
- **AC-03 · work**：V-03 81 模块 `s-project` `s.abc` 逐字节一致、墙钟较 PLAN-1600 再降 **≥25%**、`MaxRSS` 较 Phase 0 降 **≥40%**。
- **AC-04 · review**：独立终审，产出 `docs/reviews/plan-1601.md`（`verdict: pass`）。
- **AC-05 · merge**：合入 `master`，发布 `docs/reports/plan-1601.md`，更新路线并完成守卫清理。

## 8. 执行步骤

工作树：`/home/zpm/autostack/.wt/lang-1601/auto-lang`，分支：`plan-1601-dev`。

- [ ] T-01（work）：基于 PLAN-1600 合入后的 `master` 创建工作树并登记 `plan-artifacts/plan-1601`，完成 `collections-runtime` 紧凑标量列表与 `View` 代际审计。（AC-01）
- [ ] T-02（work，依赖 T-01）：实现标量 `List` 紧凑布局与快路径及 V-01 对应单测/反控。（AC-01）
- [ ] T-03（work，依赖 T-02）：实现 `collections_lower.rs` 嵌套列表直读融合（消 `place_mint/get`）与免帧联动及单测。（AC-01）
- [ ] T-04（work，依赖 T-03）：实现 `aac-bridge` + `native` 小函数跨单元内联及 L3 `fn_cache` 内联摘要失效单测。（AC-01）
- [ ] T-05（work，依赖 T-04）：执行 V-02 完整固定组与 V-03 81 模块实测 + 50 Hz 复采，记录数据至 §9。（AC-02, AC-03）
- [ ] T-06（review → merge，依赖 T-05）：独立终审（`docs/reviews/plan-1601.md`）并合入 `master`、发布 `docs/reports/plan-1601.md`、归档与守卫清理。（AC-04, AC-05）

## 9. 复审记录

- `stage: new` | `plan: PLAN-1601 r1` | `outcome: pass` | `next: work (after PLAN-1600)` | 语义基线：`master@a17b145802` + Phase 0 实测报告。已获用户正式立项与 `/goal` 授权。

## 10. 待澄清事项

无阻断待澄清事项（具体内联阈值与紧凑布局细节将在 PLAN-1600 合入后的新画像上微调确认）。
